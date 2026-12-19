use crate::catalog::Plan;
use anyhow::{Result, ensure};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};
use wasapi::*;

const RATE: usize = 48000;
const CHANNELS: usize = 2;
const SECOND: usize = RATE * CHANNELS;
fn open(mut client: AudioClient, dir: Direction) -> Result<(AudioClient, Handle)> {
    let format = WaveFormat::new(32, 32, SampleType::Float, RATE, CHANNELS, None);
    client.initialize_client(
        &format,
        dir,
        StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: 400000,
        },
        None,
    )?;
    let event = client.set_get_eventhandle()?;
    Ok((client, event))
}
struct Input {
    pid: u32,
    client: AudioClient,
    _event: Handle,
    capture: AudioCaptureClient,
    queue: VecDeque<f32>,
    scratch: Vec<f32>,
    local: u8,
    settle: Instant,
    primed: bool,
}
impl Input {
    fn new(client: AudioClient, pid: u32, local: u8) -> Result<Self> {
        let (client, event) = open(client, Direction::Capture)?;
        let capture = client.get_audiocaptureclient()?;
        client.start_stream()?;
        Ok(Self {
            pid,
            client,
            _event: event,
            capture,
            queue: VecDeque::with_capacity(SECOND / 5),
            scratch: vec![0.; SECOND / 10],
            local,
            settle: Instant::now() + Duration::from_millis(120),
            primed: false,
        })
    }
    fn mix(&mut self, out: &mut [f32], local: u8, send: f32) -> Result<()> {
        if local != self.local {
            self.local = local;
            self.settle = Instant::now() + Duration::from_millis(120);
            self.queue.clear();
            self.primed = false;
        }
        while self.capture.get_next_packet_size()?.unwrap_or(0) > 0 {
            let (frames, _) = self
                .capture
                .read_from_device(bytemuck::cast_slice_mut(&mut self.scratch))?;
            if frames == 0 {
                break;
            }
            if Instant::now() >= self.settle {
                self.queue
                    .extend(&self.scratch[..frames as usize * CHANNELS]);
            }
            if self.queue.len() > SECOND / 12 {
                self.queue.drain(..self.queue.len() - SECOND / 25);
            }
        }
        if !self.primed && self.queue.len() < out.len() + SECOND / 100 {
            return Ok(());
        }
        let n = out.len().min(self.queue.len());
        self.primed = n == out.len();
        let scale = send / local as f32;
        for (dst, s) in out.iter_mut().zip(self.queue.drain(..n)) {
            *dst += s * scale;
        }
        Ok(())
    }
}
impl Drop for Input {
    fn drop(&mut self) {
        let _ = self.client.stop_stream();
    }
}
#[derive(Default)]
struct Dynamics {
    hold: usize,
    duck: f32,
    attenuation: f32,
}
impl Dynamics {
    fn voice(&mut self, buf: &[f32], enabled: bool) -> f32 {
        if enabled && buf.iter().any(|s| s.abs() > 0.035) {
            self.hold = SECOND / 4;
        }
        self.hold = self.hold.saturating_sub(buf.len());
        let target = if enabled && self.hold > 0 { 0.72 } else { 0. };
        let time = if target > self.duck { 0.03 } else { 0.28 };
        self.duck +=
            (target - self.duck) * (1. - (-(buf.len() as f32) / (time * SECOND as f32)).exp());
        1. - self.duck
    }
    fn limit(&mut self, buf: &mut [f32]) -> f32 {
        let mut peak = 0f32;
        for v in buf.iter_mut() {
            if !v.is_finite() {
                *v = 0.;
            }
            peak = peak.max(v.abs());
        }
        let required = 1. - 0.96 / peak.max(0.96);
        self.attenuation = self.attenuation.max(required);
        let gain = 1. - self.attenuation;
        for v in buf.iter_mut() {
            *v = (*v * gain).clamp(-0.96, 0.96);
        }
        self.attenuation *= (-(buf.len() as f32) / (0.1 * SECOND as f32)).exp();
        peak * gain
    }
}
pub struct Mixer {
    output: AudioClient,
    event: Handle,
    render: AudioRenderClient,
    inputs: Vec<Input>,
    buffer: Vec<f32>,
    dynamics: Dynamics,
    test: Option<Vec<f32>>,
    cursor: usize,
}
impl Mixer {
    pub fn start(p: &Plan, preview: bool) -> Result<Self> {
        let devices = DeviceEnumerator::new()?;
        let (output, event) = open(
            devices.get_device(&p.output)?.get_iaudioclient()?,
            Direction::Render,
        )?;
        let render = output.get_audiorenderclient()?;
        let mut inputs = vec![];
        if !p.mic.is_empty() {
            inputs.push(Input::new(
                devices.get_device(&p.mic)?.get_iaudioclient()?,
                0,
                100,
            )?);
        }
        for (&pid, &(local, _)) in &p.sources {
            inputs.push(Input::new(
                AudioClient::new_application_loopback_client(pid, true)?,
                pid,
                local,
            )?);
        }
        output.start_stream()?;
        Ok(Self {
            output,
            event,
            render,
            inputs,
            buffer: vec![0.; SECOND / 5],
            dynamics: Dynamics::default(),
            test: preview.then(|| Vec::with_capacity(SECOND * 4)),
            cursor: 0,
        })
    }
    pub fn tick(&mut self, p: &Plan) -> Result<(f32, bool, bool)> {
        self.event.wait_for_event(250)?;
        let n = self.output.get_available_space_in_frames()? as usize * CHANNELS;
        ensure!(n <= self.buffer.len(), "Слишком большой буфер выхода");
        if n == 0 {
            return Ok((0., false, false));
        }
        let buf = &mut self.buffer[..n];
        buf.fill(0.);
        if let Some(test) = &self.test
            && test.len() >= 4 * SECOND
        {
            let count = n.min(test.len() - self.cursor);
            buf[..count].copy_from_slice(&test[self.cursor..self.cursor + count]);
            self.cursor += count;
            self.render
                .write_to_device(bytemuck::cast_slice(buf), None)?;
            return Ok((0., true, self.cursor == test.len()));
        }
        let mut music = 1.;
        for input in &mut self.inputs {
            if input.pid == 0 {
                input.mix(buf, 100, p.level as f32)?;
                music = self.dynamics.voice(buf, p.duck);
            } else {
                let (local, send) = p.sources[&input.pid];
                input.mix(buf, local, send as f32 * music)?;
            }
        }
        let peak = self.dynamics.limit(buf);
        if let Some(test) = &mut self.test {
            test.extend_from_slice(buf);
            buf.fill(0.);
        }
        self.render
            .write_to_device(bytemuck::cast_slice(buf), None)?;
        Ok((peak, false, false))
    }
}
impl Drop for Mixer {
    fn drop(&mut self) {
        let _ = self.output.stop_stream();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overload() {
        let mut d = Dynamics::default();
        let mut x = [-3., 2., f32::NAN];
        d.limit(&mut x);
        assert!(x.iter().all(|s| s.abs() <= 0.96));
        assert!(x[0] < -0.95);
    }
    #[test]
    fn speech_releases() {
        let mut d = Dynamics::default();
        for _ in 0..15 {
            d.voice(&[0.1; 960], true);
        }
        assert!(d.duck > 0.7);
        for _ in 0..200 {
            d.voice(&[0.; 960], true);
        }
        assert!(d.duck < 0.01);
    }
}
