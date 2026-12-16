use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use windows::{
    core::w,
    Win32::{
        Foundation::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
const CALLBACK: u32 = WM_APP + 721;
const OPEN: u32 = WM_APP + 722;
const STATUS: u32 = WM_APP + 723;
static WINDOW: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub fn status(active: bool) {
    if RECORDING.swap(active, Relaxed) != active {
        let h = WINDOW.load(Relaxed);
        if h != 0 {
            unsafe {
                let _ = PostMessageW(HWND(h as _), STATUS, WPARAM(0), LPARAM(0));
            }
        }
    }
}

static CHECK: AtomicBool = AtomicBool::new(false);
pub fn check_requested() -> bool {
    CHECK.swap(false, Relaxed)
}
static TASKBAR: AtomicU32 = AtomicU32::new(0);
static INSTALLED: AtomicBool = AtomicBool::new(false);
static QUITTING: AtomicBool = AtomicBool::new(false);
static RECORDING: AtomicBool = AtomicBool::new(false);
pub fn existing(background: bool) -> bool {
    unsafe {
        for title in [w!("Flick by Tithiss"), w!("Fynroll")] {
            let Ok(h) = FindWindowW(None, title) else {
                continue;
            };
            if !GetPropW(h, w!("Fynroll.Tray.v2")).is_invalid() {
                return background || PostMessageW(h, OPEN, WPARAM(0), LPARAM(0)).is_ok();
            }
        }
        false
    }
}
unsafe fn icon(h: HWND, op: NOTIFY_ICON_MESSAGE) -> bool {
    let mut data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as _,
        hWnd: h,
        uID: 1,
        uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
        uCallbackMessage: CALLBACK,
        ..Default::default()
    };
    if op != NIM_DELETE {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetModuleHandleW(name: *const u16) -> HMODULE;
        }
        let module = GetModuleHandleW(std::ptr::null());
        let mut id = LoadImageW(
            HINSTANCE(module.0),
            windows::core::PCWSTR(1usize as _),
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_SHARED,
        )
        .map(|h| h.0 as isize)
        .unwrap_or(0);
        if id == 0 {
            id = SendMessageW(h, WM_GETICON, WPARAM(ICON_SMALL as _), LPARAM(0)).0;
        }
        if id == 0 {
            id = SendMessageW(h, WM_GETICON, WPARAM(ICON_BIG as _), LPARAM(0)).0;
        }
        data.hIcon = if id == 0 {
            LoadIconW(None, IDI_APPLICATION).unwrap_or_default()
        } else {
            HICON(id as _)
        };
        let tip = if RECORDING.load(Relaxed) {
            "Flick  •  Buffering"
        } else {
            "Flick  •  Standby"
        };
        for (a, b) in data.szTip.iter_mut().zip(tip.encode_utf16()) {
            *a = b;
        }
    }
    Shell_NotifyIconW(op, &data).as_bool()
}
unsafe fn restore(h: HWND) {
    let _ = ShowWindow(
        h,
        if IsIconic(h).as_bool() {
            SW_RESTORE
        } else {
            SW_SHOW
        },
    );
    let _ = SetForegroundWindow(h);
}
unsafe extern "system" fn proc(
    h: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if msg != 0 && msg == TASKBAR.load(Relaxed) {
        let ok = icon(h, NIM_ADD);
        INSTALLED.store(ok, Relaxed);
        if !ok {
            restore(h);
        }
        return LRESULT(0);
    }
    match msg {
        STATUS => {
            icon(h, NIM_MODIFY);
            return LRESULT(0);
        }
        WM_CLOSE if INSTALLED.load(Relaxed) && !QUITTING.load(Relaxed) => {
            let _ = ShowWindow(h, SW_HIDE);
            return LRESULT(0);
        }
        OPEN => {
            CHECK.store(true, Relaxed);
            restore(h);
            return LRESULT(0);
        }
        CALLBACK => {
            match lp.0 as u32 {
                WM_LBUTTONUP => restore(h),
                WM_RBUTTONUP | WM_CONTEXTMENU => {
                    if let Ok(menu) = CreatePopupMenu() {
                        let _ = AppendMenuW(menu, MF_STRING, 1, w!("Open Flick"));
                        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
                        let _ = AppendMenuW(menu, MF_STRING, 2, w!("Quit Flick"));
                        let mut p = POINT::default();
                        let _ = GetCursorPos(&mut p);
                        let _ = SetForegroundWindow(h);
                        let cmd = TrackPopupMenu(
                            menu,
                            TPM_RETURNCMD | TPM_RIGHTBUTTON,
                            p.x,
                            p.y,
                            0,
                            h,
                            None,
                        )
                        .0;
                        let _ = DestroyMenu(menu);
                        let _ = PostMessageW(h, WM_NULL, WPARAM(0), LPARAM(0));
                        match cmd {
                            1 => restore(h),
                            2 => quit(h),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            return LRESULT(0);
        }
        WM_NCDESTROY => {
            icon(h, NIM_DELETE);
            let _ = RemovePropW(h, w!("Fynroll.Tray.v2"));
            let _ = RemoveWindowSubclass(h, Some(proc), 1);
        }
        _ => {}
    }
    DefSubclassProc(h, msg, wp, lp)
}
unsafe fn quit(h: HWND) {
    QUITTING.store(true, Relaxed);

    let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
    let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
}
pub struct Tray(HWND);
impl Tray {
    pub fn install(cc: &eframe::CreationContext) -> Option<Self> {
        unsafe {
            let RawWindowHandle::Win32(handle) = cc.window_handle().ok()?.as_raw() else {
                return None;
            };
            let h = HWND(handle.hwnd.get() as _);
            TASKBAR.store(RegisterWindowMessageW(w!("TaskbarCreated")), Relaxed);
            if !SetWindowSubclass(h, Some(proc), 1, 0).as_bool() {
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                return None;
            }
            let mut installed = icon(h, NIM_ADD);
            if !installed && crate::startup::background() {
                for _ in 0..10 {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                    installed = icon(h, NIM_ADD);
                    if installed {
                        break;
                    }
                }
            }
            if !installed {
                let _ = RemoveWindowSubclass(h, Some(proc), 1);
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                return None;
            }
            INSTALLED.store(true, Relaxed);
            WINDOW.store(h.0 as usize, Relaxed);

            let _ = SetPropW(h, w!("Fynroll.Tray.v2"), HANDLE(1usize as _));
            Some(Self(h))
        }
    }
    pub fn exit(&self) {
        unsafe { quit(self.0) }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            icon(self.0, NIM_DELETE);
        }
    }
}
