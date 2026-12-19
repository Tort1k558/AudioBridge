use egui::Context;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
static HIDDEN: AtomicBool = AtomicBool::new(false);
use std::sync::mpsc::{self, Receiver};
use windows::{
    Win32::{
        Foundation::*,
        System::Threading::CreateMutexW,
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};

pub fn unique() -> windows::core::Result<bool> {
    unsafe {
        let _guard = CreateMutexW(None, false, w!("Local\\AudioBridge.Mixer.2"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            show(true);
            return Ok(false);
        }
        Ok(true)
    }
}
pub fn show(visible: bool) {
    unsafe {
        if let Ok(hwnd) = FindWindowW(None, w!("AudioBridge 2")) {
            HIDDEN.store(!visible, Ordering::Relaxed);
            let _ = ShowWindow(hwnd, if visible { SW_RESTORE } else { SW_HIDE });
            if visible {
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}
pub enum Action {
    Toggle,
    Mic,
    Unavailable,
    NoTray,
    Tray,
}
pub struct Shell {
    pub rx: Receiver<Action>,
    active: Arc<AtomicBool>,
    thread_id: u32,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl Shell {
    pub fn set_active(&self, active: bool) {
        self.active.store(active, Ordering::Relaxed);
    }
    pub fn start(ctx: Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let (ready, id) = mpsc::channel();
        let active = Arc::new(AtomicBool::new(false));
        let fast = active.clone();
        let worker = std::thread::spawn(move || unsafe {
            let Ok(window) = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("AudioBridgeEvents"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            ) else {
                let _ = tx.send(Action::NoTray);
                return;
            };
            let _ = ready.send(windows::Win32::System::Threading::GetCurrentThreadId());
            let mut icon = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: window,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_APP + 1,
                hIcon: LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
                ..Default::default()
            };
            for (c, v) in icon
                .szTip
                .iter_mut()
                .zip("AudioBridge • Ctrl + Alt + M".encode_utf16())
            {
                *c = v;
            }
            let add = || {
                let _ = tx.send(if Shell_NotifyIconW(NIM_ADD, &icon).as_bool() {
                    Action::Tray
                } else {
                    Action::NoTray
                });
                ctx.request_repaint();
            };
            add();
            let restart = RegisterWindowMessageW(w!("TaskbarCreated"));
            for (id, key) in [(1, VK_M), (2, VK_V)] {
                if RegisterHotKey(
                    Some(window),
                    id,
                    MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                    key.0 as u32,
                )
                .is_err()
                {
                    let _ = tx.send(Action::Unavailable);
                }
            }
            let mut msg = MSG::default();
            let mut ticks = 0;
            SetTimer(Some(window), 1, 65, None);
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                if msg.message == WM_TIMER {
                    ticks = (ticks + 1) % 15;
                    if (ticks == 0 || fast.load(Ordering::Relaxed))
                        && !HIDDEN.load(Ordering::Relaxed)
                    {
                        ctx.request_repaint();
                    }
                } else if msg.message == WM_HOTKEY {
                    let _ = tx.send(if msg.wParam.0 == 1 {
                        Action::Toggle
                    } else {
                        Action::Mic
                    });
                    ctx.request_repaint();
                } else if msg.message == WM_APP + 1 && msg.lParam.0 as u32 == WM_LBUTTONUP {
                    show(true);
                    ctx.request_repaint();
                } else if msg.message == restart {
                    add();
                } else {
                    DispatchMessageW(&msg);
                }
            }
            let _ = Shell_NotifyIconW(NIM_DELETE, &icon);
            let _ = DestroyWindow(window);
        });
        Self {
            rx,
            active,
            thread_id: id.recv().unwrap_or_default(),
            worker: Some(worker),
        }
    }
}
impl Drop for Shell {
    fn drop(&mut self) {
        if self.thread_id != 0 {
            unsafe {
                let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(t) = self.worker.take() {
            let _ = t.join();
        }
    }
}
