use anyhow::{Context, Result, ensure};
use wasapi::{DeviceEnumerator, Direction, Role};
use windows::{
    Win32::{
        Media::Audio::{ERole, eCommunications, eConsole, eMultimedia},
        System::Com::{CLSCTX_ALL, CoCreateInstance},
    },
    core::{GUID, HRESULT, HSTRING, IUnknown_Vtbl, Interface, PCWSTR},
};

// Windows PolicyConfig: IUnknown followed by ten audio policy methods before SetDefaultEndpoint.
windows::core::imp::define_interface!(Policy, PolicyVtable, 0xf8679f50_850a_41cf_9c72_430f290290c8);
#[repr(C)]
pub struct PolicyVtable {
    base: IUnknown_Vtbl,
    reserved: [usize; 10],
    set_default: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, ERole) -> HRESULT,
}
const CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const ROLES: [ERole; 3] = [eConsole, eMultimedia, eCommunications];

fn defaults() -> Result<Vec<String>> {
    let d = DeviceEnumerator::new()?;
    [Role::Console, Role::Multimedia, Role::Communications]
        .into_iter()
        .map(|r| {
            Ok(d.get_default_device_for_role(Direction::Capture, r)?
                .get_id()?)
        })
        .collect()
}
pub fn is_default(id: &str) -> bool {
    !id.is_empty() && defaults().is_ok_and(|items| items.iter().all(|v| v == id))
}
fn set(policy: &Policy, id: &str, role: ERole) -> Result<()> {
    let path = HSTRING::from(id);
    unsafe {
        (policy.vtable().set_default)(policy.as_raw(), PCWSTR(path.as_ptr()), role).ok()?;
    }
    Ok(())
}
pub struct TemporaryInput {
    previous: Vec<String>,
    cable: String,
    policy: Policy,
}
impl TemporaryInput {
    pub fn activate(cable: &str) -> Result<Self> {
        let previous = defaults()?;
        let policy = unsafe { CoCreateInstance(&CLIENT, None, CLSCTX_ALL) }?;
        let guard = Self {
            previous,
            cable: cable.into(),
            policy,
        };
        for (role, old) in ROLES.iter().zip(&guard.previous) {
            if old != cable {
                set(&guard.policy, cable, *role)?;
            }
        }
        ensure!(is_default(cable), "Windows не переключила микрофон");
        Ok(guard)
    }
    pub fn restore(&mut self) -> Result<()> {
        if self.previous.is_empty() {
            return Ok(());
        }
        let current = defaults()?;
        let mut error = None;
        for (i, role) in ROLES.iter().enumerate() {
            if current[i] == self.cable
                && self.previous[i] != self.cable
                && let Err(e) = set(&self.policy, &self.previous[i], *role)
            {
                error = Some(e);
            }
        }
        if let Some(e) = error {
            return Err(e).context("Проверьте микрофон в настройках звука Windows");
        }
        self.previous.clear();
        Ok(())
    }
}
impl Drop for TemporaryInput {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}
