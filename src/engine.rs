use crate::{
    audio::Mixer,
    catalog::{Catalog, Controller, Plan},
    settings::Settings,
};
use anyhow::{Result, bail};
use std::{
    sync::{
        Arc, Mutex,
        mpsc::{self, RecvTimeoutError},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[derive(Default, Clone, Copy, PartialEq)]
pub enum Mode {
    #[default]
    Idle,
    Live,
    Test,
}
#[derive(Default)]
pub struct State {
    pub catalog: Arc<Catalog>,
    pub mode: Mode,
    pub peak: f32,
    pub playing: bool,
    pub ready: bool,
    pub waiting: bool,
    pub error: String,
    epoch: u64,
}
type Shared = Arc<Mutex<State>>;
pub struct Engine {
    pub state: Shared,
    commands: Option<mpsc::Sender<Command>>,
    workers: Vec<JoinHandle<()>>,
}
impl Engine {
    pub fn new(cfg: &Settings) -> Self {
        let state = Shared::default();
        let (tx, rx) = mpsc::channel();
        let (plans, feed) = mpsc::channel();
        let a = state.clone();
        let b = state.clone();
        let control = thread::spawn(move || {
            if let Err(e) = control_loop(&a, rx, plans) {
                fail(&a, None, e);
            }
        });
        let audio = thread::spawn(move || {
            if let Err(e) = audio_loop(&b, feed) {
                fail(&b, None, e);
            }
        });
        let engine = Self {
            state,
            commands: Some(tx),
            workers: vec![control, audio],
        };
        engine.update(cfg, Mode::Idle);
        engine
    }
    pub fn update(&self, cfg: &Settings, mode: Mode) {
        let mut s = self.state.lock().unwrap();
        if s.mode != mode || mode == Mode::Idle {
            s.epoch += 1;
            s.peak = 0.;
            s.ready = false;
            s.playing = false;
            s.waiting = false;
        }
        s.mode = mode;
        s.error.clear();
        if self
            .commands
            .as_ref()
            .unwrap()
            .send((s.epoch, mode, cfg.clone()))
            .is_err()
        {
            s.mode = Mode::Idle;
            s.error = "Аудиосервис остановлен".into();
        }
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.state.lock().unwrap().mode = Mode::Idle;
        self.commands.take();
        for t in self.workers.drain(..) {
            let _ = t.join();
        }
    }
}
fn fail(state: &Shared, epoch: Option<u64>, e: anyhow::Error) {
    let mut s = state.lock().unwrap();
    if epoch.is_none_or(|v| v == s.epoch) {
        s.mode = Mode::Idle;
        s.ready = false;
        s.peak = 0.;
        s.error = format!("{e:#}");
    }
}
type Command = (u64, Mode, Settings);
type Request = (u64, Mode, Plan);
fn control_loop(
    state: &Shared,
    rx: mpsc::Receiver<Command>,
    tx: mpsc::Sender<Request>,
) -> Result<()> {
    wasapi::initialize_mta().ok()?;
    let mut ctrl = Controller::default();
    let mut command = (0, Mode::Idle, Settings::default());
    let mut next = Instant::now();
    let mut catalog = Arc::new(Catalog::default());
    loop {
        match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(new) => {
                command = new;
                for newer in rx.try_iter() {
                    command = newer;
                }
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {}
        }
        let (epoch, mode, ref cfg) = command;
        let current = || {
            let s = state.lock().unwrap();
            s.epoch == epoch && s.mode == mode
        };
        let result = (|| -> Result<()> {
            if next <= Instant::now() {
                next = Instant::now() + Duration::from_millis(1200);
                catalog = match ctrl.scan() {
                    Ok(c) => Arc::new(c),
                    Err(e) => {
                        catalog = Arc::new(Catalog::default());
                        state.lock().unwrap().catalog = catalog.clone();
                        return Err(e);
                    }
                };
                state.lock().unwrap().catalog = catalog.clone();
            }
            if mode == Mode::Idle || !current() {
                ctrl.reset();
                return Ok(());
            }
            if !catalog.warning.is_empty() {
                bail!("{}", catalog.warning);
            }
            let p = ctrl.route(&catalog, cfg, mode == Mode::Live)?;
            tx.send((epoch, mode, p))?;
            Ok(())
        })();
        if let Err(e) = result {
            ctrl.reset();
            fail(state, Some(epoch), e);
        }
    }
}
fn audio_loop(state: &Shared, rx: mpsc::Receiver<Request>) -> Result<()> {
    wasapi::initialize_mta().ok()?;
    let mut active: Option<(u64, Plan, Mixer)> = None;
    let mut input: Option<(u64, crate::default_input::TemporaryInput)> = None;
    loop {
        if let Some((id, _)) = &input
            && {
                let s = state.lock().unwrap();
                s.mode != Mode::Live || s.epoch != *id
            }
            && let Some((_, mut guard)) = input.take()
            && let Err(e) = guard.restore()
        {
            fail(state, None, e);
        }
        let req = if active.is_none() {
            let timeout = if input.is_some() {
                Duration::from_millis(50)
            } else {
                Duration::from_secs(60)
            };
            match rx.recv_timeout(timeout) {
                Ok(p) => Some(p),
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
                Err(RecvTimeoutError::Timeout) => continue,
            }
        } else {
            rx.try_recv().ok()
        };
        if let Some(mut req) = req {
            for newer in rx.try_iter() {
                req = newer;
            }
            let (epoch, mode, p) = req;
            {
                let s = state.lock().unwrap();
                if epoch != s.epoch || mode != s.mode {
                    continue;
                }
            }
            if p.mic.is_empty() && p.sources.is_empty() {
                active = None;
                let mut s = state.lock().unwrap();
                s.waiting = true;
                s.ready = false;
                s.peak = 0.;
                continue;
            }
            if let Some((id, old, _)) = &mut active
                && *id == epoch
                && old.output == p.output
                && old.mic == p.mic
                && old.sources.keys().eq(p.sources.keys())
            {
                *old = p;
            } else {
                active = None;
                match Mixer::start(&p, mode == Mode::Test) {
                    Ok(m) => active = Some((epoch, p, m)),
                    Err(e) => {
                        fail(state, Some(epoch), e);
                        continue;
                    }
                }
            }
        }
        if let Some((epoch, p, m)) = &mut active {
            {
                let s = state.lock().unwrap();
                if *epoch != s.epoch || s.mode == Mode::Idle {
                    active = None;
                    continue;
                }
            }
            if input.is_none() && !p.switch_to.is_empty() {
                match crate::default_input::TemporaryInput::activate(&p.switch_to) {
                    Ok(guard) => input = Some((*epoch, guard)),
                    Err(e) => {
                        fail(
                            state,
                            Some(*epoch),
                            anyhow::anyhow!(
                                "Выберите CABLE Output в игре и отключите автопереключение. {e}"
                            ),
                        );
                        active = None;
                        continue;
                    }
                }
            }
            match m.tick(p) {
                Ok((peak, playing, done)) => {
                    let mut s = state.lock().unwrap();
                    if *epoch != s.epoch {
                        continue;
                    }
                    s.ready = true;
                    s.waiting = false;
                    s.peak = peak.max(s.peak * 0.94);
                    s.playing = playing;
                    if done {
                        s.mode = Mode::Idle;
                        s.ready = false;
                        s.peak = 0.;
                        active = None;
                    }
                }
                Err(e) => {
                    fail(state, Some(*epoch), e);
                    active = None;
                }
            }
        }
    }
}
