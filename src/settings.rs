use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};
use windows::{
    Win32::Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MoveFileExW},
    core::HSTRING,
};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub path: String,
    pub enabled: bool,
    pub local: u8,
    pub send: u8,
}
pub fn name(path: &str) -> &str {
    Path::new(path)
        .file_stem()
        .and_then(|v| v.to_str())
        .unwrap_or(path)
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub mic: String,
    pub voice: bool,
    #[serde(default = "auto_input")]
    pub auto_input: bool,
    pub level: u8,
    pub duck: bool,
    pub tracks: Vec<Track>,
}
fn auto_input() -> bool {
    true
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            mic: String::new(),
            voice: false,
            auto_input: true,
            level: 85,
            duck: false,
            tracks: vec![],
        }
    }
}
pub fn location() -> Result<PathBuf> {
    Ok(PathBuf::from(
        std::env::var_os("LOCALAPPDATA").ok_or_else(|| anyhow::anyhow!("LOCALAPPDATA"))?,
    )
    .join("AudioBridge")
    .join("settings.json"))
}
impl Settings {
    pub fn read(path: &Path) -> Result<Self> {
        ensure!(
            fs::metadata(path)?.len() < 1024 * 1024,
            "Файл слишком большой"
        );
        let s: Self = serde_json::from_slice(&fs::read(path)?)?;
        let mut seen = HashSet::new();
        ensure!(
            s.level <= 100
                && s.tracks.iter().all(|t| t.send <= 100
                    && (5..=100).contains(&t.local)
                    && Path::new(&t.path).is_absolute()
                    && seen.insert(t.path.to_lowercase())),
            "Проверьте настройки каналов"
        );
        Ok(s)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        unsafe {
            MoveFileExW(
                &HSTRING::from(tmp.as_os_str()),
                &HSTRING::from(path.as_os_str()),
                MOVEFILE_REPLACE_EXISTING,
            )?;
        }
        Ok(())
    }
}
