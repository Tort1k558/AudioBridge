use crate::settings::Settings;
use anyhow::{Result, ensure};
use std::collections::{BTreeMap, HashMap, HashSet};
use wasapi::{DeviceEnumerator, Direction};
use windows::{
    Win32::{
        Foundation::CloseHandle,
        Media::Audio::*,
        System::{Com::CLSCTX_ALL, Diagnostics::ToolHelp::*, Threading::*},
    },
    core::{Interface, PWSTR},
};

#[derive(Default, Clone)]
pub struct Catalog {
    pub mics: Vec<(String, String)>,
    pub apps: BTreeMap<String, u8>,
    pub cable: String,
    pub input: String,
    pub default_input: bool,
    pub active: HashSet<String>,
    pub windows: HashSet<String>,
    pub output: String,
    pub warning: String,
}
#[derive(Clone, PartialEq, Default)]
pub struct Plan {
    pub output: String,
    pub mic: String,
    pub level: u8,
    pub duck: bool,
    pub switch_to: String,
    pub sources: BTreeMap<u32, (u8, u8)>,
}
struct Session {
    id: String,
    pid: u32,
    path: String,
    volume: ISimpleAudioVolume,
}
struct Override {
    volume: ISimpleAudioVolume,
    original: f32,
    applied: f32,
}
impl Drop for Override {
    fn drop(&mut self) {
        unsafe {
            if self
                .volume
                .GetMasterVolume()
                .is_ok_and(|v| (v - self.applied).abs() < 0.0001)
            {
                let _ = self.volume.SetMasterVolume(self.original, std::ptr::null());
            }
        }
    }
}
#[derive(Default)]
pub struct Controller {
    sessions: Vec<Session>,
    overrides: HashMap<String, Override>,
}
fn image(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut path = [0u16; 2048];
        let mut size = path.len() as u32;
        let result = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_FORMAT(0),
            PWSTR(path.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(h);
        result.ok()?;
        Some(String::from_utf16_lossy(&path[..size as usize]))
    }
}
fn parents() -> Result<HashMap<u32, u32>> {
    let mut map = HashMap::new();
    unsafe {
        let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
        let mut e = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(h, &mut e);
        while ok.is_ok() {
            map.insert(e.th32ProcessID, e.th32ParentProcessID);
            ok = Process32NextW(h, &mut e);
        }
        let _ = CloseHandle(h);
    }
    Ok(map)
}
fn visible_apps() -> HashSet<String> {
    use windows::Win32::{
        Foundation::{HWND, LPARAM},
        UI::WindowsAndMessaging::*,
    };
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> windows::core::BOOL {
        unsafe {
            if IsWindowVisible(hwnd).as_bool()
                && GetWindowTextLengthW(hwnd) > 0
                && GetWindow(hwnd, GW_OWNER).is_err()
            {
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid != std::process::id()
                    && let Some(path) = image(pid)
                {
                    // EnumWindows calls this synchronously with the set owned by visible_apps.
                    (*(data.0 as *mut HashSet<String>)).insert(path);
                }
            }
        }
        true.into()
    }
    let mut paths = HashSet::new();
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(std::ptr::addr_of_mut!(paths) as isize));
    }
    paths
}
fn is_cable(name: &str, side: &str) -> bool {
    name.contains(side) && name.contains("VB-Audio Virtual Cable")
}
impl Controller {
    pub fn scan(&mut self) -> Result<Catalog> {
        let mut c = Catalog::default();
        let devices = DeviceEnumerator::new()?;
        c.windows = visible_apps();
        for device in &devices.get_device_collection(Direction::Capture)? {
            let d = device?;
            let name = d.get_friendlyname()?;
            if is_cable(&name, "CABLE Output") {
                c.input = d.get_id()?;
                c.default_input = crate::default_input::is_default(&c.input);
            } else {
                c.mics.push((d.get_id()?, name));
            }
        }
        let default = devices.get_default_device(Direction::Render)?.get_id()?;
        let tree = parents()?;
        let mut sessions = vec![];
        for device in &devices.get_device_collection(Direction::Render)? {
            let d = device?;
            let cable = is_cable(&d.get_friendlyname()?, "CABLE Input");
            if cable {
                c.cable = d.get_id()?;
                if c.cable == default {
                    c.warning = "Выберите наушники вместо CABLE Input как выход Windows".into();
                }
            }
            unsafe {
                let manager: IAudioSessionManager2 = d.as_immdevice().Activate(CLSCTX_ALL, None)?;
                let list = manager.GetSessionEnumerator()?;
                for i in 0..list.GetCount()? {
                    let s = list.GetSession(i)?;
                    let state = s.GetState()?;
                    if state == AudioSessionStateExpired {
                        continue;
                    }
                    let control = s.cast::<IAudioSessionControl2>()?;
                    let mut pid = control.GetProcessId()?;
                    if pid == std::process::id() {
                        continue;
                    }
                    if cable {
                        if state == AudioSessionStateActive && c.cable != default {
                            let app = image(pid)
                                .map(|p| crate::settings::name(&p).to_owned())
                                .unwrap_or_else(|| "Приложение".into());
                            c.warning = format!(
                                "{app}: в микшере Windows выберите выход «По умолчанию» вместо CABLE Input."
                            );
                        }
                        continue;
                    }
                    if pid == 0 {
                        continue;
                    }
                    let Some(path) = image(pid) else { continue };
                    for _ in 0..32 {
                        let Some(&parent) = tree.get(&pid) else { break };
                        if parent == pid || image(parent).as_ref() != Some(&path) {
                            break;
                        }
                        pid = parent;
                    }
                    let volume = s.cast::<ISimpleAudioVolume>()?;
                    let local = (volume.GetMasterVolume()? * 100.).round() as u8;
                    if state == AudioSessionStateActive {
                        c.active.insert(path.clone());
                    }
                    c.apps.insert(path.clone(), local);
                    let raw = control.GetSessionInstanceIdentifier()?;
                    let id = raw.to_string();
                    windows::Win32::System::Com::CoTaskMemFree(Some(raw.0.cast()));
                    sessions.push(Session {
                        id: id?,
                        pid,
                        path,
                        volume,
                    });
                }
            }
        }
        if c.input.is_empty() || c.cable.is_empty() {
            c.warning = "Нужны активные CABLE Input и CABLE Output".into();
        }
        c.output = default;
        self.sessions = sessions;
        Ok(c)
    }
    pub fn route(&mut self, c: &Catalog, cfg: &Settings, running: bool) -> Result<Plan> {
        let mut p = Plan {
            output: if running {
                c.cable.clone()
            } else {
                c.output.clone()
            },
            switch_to: if running && cfg.auto_input {
                c.input.clone()
            } else {
                String::new()
            },
            level: cfg.level,
            duck: cfg.duck,
            ..Default::default()
        };
        if cfg.voice {
            ensure!(
                c.mics.iter().any(|(id, _)| id == &cfg.mic),
                "Выберите доступный микрофон"
            );
            p.mic = cfg.mic.clone();
        }
        let tree = parents()?;
        let mut active = HashSet::new();
        for s in &self.sessions {
            let Some(t) = cfg.tracks.iter().find(|t| t.enabled && s.path == t.path) else {
                continue;
            };
            ensure!(
                image(s.pid).as_ref() == Some(&s.path),
                "Источник перезапускается"
            );
            let id = s.id.clone();
            active.insert(id.clone());
            let target = t.local as f32 / 100.;
            unsafe {
                let current = s.volume.GetMasterVolume()?;
                let entry = self.overrides.entry(id).or_insert_with(|| Override {
                    volume: s.volume.clone(),
                    original: current,
                    applied: current,
                });
                if (current - target).abs() > 0.0001 {
                    s.volume.SetMasterVolume(target, std::ptr::null())?;
                    entry.applied = target;
                }
            }
            p.sources.insert(s.pid, (t.local, t.send));
        }
        self.overrides.retain(|id, _| active.contains(id));
        for &root in p.sources.keys() {
            let mut pid = root;
            for _ in 0..64 {
                let Some(&parent) = tree.get(&pid) else { break };
                ensure!(
                    !p.sources.contains_key(&parent),
                    "Уберите вложенный процесс из микса"
                );
                pid = parent;
            }
        }
        Ok(p)
    }
    pub fn reset(&mut self) {
        self.overrides.clear();
    }
}
