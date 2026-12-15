use windows::Win32::{
    Foundation::HWND,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
pub const LENGTHS: [u32; 4] = [30, 60, 90, 120];
pub const MODS: [&str; 8] = [
    "None",
    "Alt",
    "Ctrl",
    "Ctrl+Alt",
    "Shift",
    "Alt+Shift",
    "Ctrl+Shift",
    "Ctrl+Alt+Shift",
];
#[derive(Copy, Clone, Default, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Key {
    pub code: u32,
    pub mods: u32,
}
pub type Keys = [Key; 4];
pub fn initial(seconds: u32) -> Keys {
    let mut keys = Keys::default();
    if let Some(i) = LENGTHS.iter().position(|&n| n == seconds) {
        keys[i].code = VK_F8.0 as u32;
    }
    keys
}
impl Key {
    pub fn name(self) -> String {
        match self.code {
            0x70..=0x87 => format!("F{}", self.code - 0x6f),
            48..=57 | 65..=90 => char::from_u32(self.code).unwrap().to_string(),
            _ => "—".into(),
        }
    }
    pub fn label(self) -> String {
        if self.mods == 0 || self.code == 0 {
            self.name()
        } else {
            format!("{}+{}", MODS[self.mods as usize], self.name())
        }
    }
    pub fn valid(self) -> bool {
        self.mods < 8
            && match self.code {
                0 | 0x70..=0x7a | 0x7c..=0x87 => true,
                48..=57 | 65..=90 => self.mods & 3 != 0,
                _ => false,
            }
    }
}
pub fn valid(keys: &Keys) -> bool {
    keys.iter()
        .enumerate()
        .all(|(i, k)| k.valid() && (k.code == 0 || !keys[..i].contains(k)))
}
pub fn capacity(keys: &Keys, button: u32) -> u32 {
    keys.iter()
        .zip(LENGTHS)
        .filter(|(k, _)| k.code != 0)
        .map(|(_, n)| n)
        .fold(button, u32::max)
}
const BASE: i32 = 42;
#[derive(Default)]
pub struct Registered {
    pub active: [bool; 4],
}
impl Registered {
    pub fn release(&mut self) {
        for (i, set) in self.active.iter_mut().enumerate() {
            if *set {
                unsafe {
                    let _ = UnregisterHotKey(HWND::default(), BASE + i as i32);
                }
                *set = false;
            }
        }
        while self.poll().is_some() {}
    }
    pub fn register(&mut self, keys: &Keys) {
        for (i, k) in keys.iter().enumerate() {
            if !self.active[i] && k.code != 0 {
                self.active[i] = unsafe {
                    RegisterHotKey(
                        HWND::default(),
                        BASE + i as i32,
                        MOD_NOREPEAT | HOT_KEY_MODIFIERS(k.mods),
                        k.code,
                    )
                    .is_ok()
                };
            }
        }
    }
    pub fn poll(&self) -> Option<u32> {
        let mut msg = MSG::default();
        while unsafe {
            PeekMessageW(&mut msg, HWND::default(), WM_HOTKEY, WM_HOTKEY, PM_REMOVE).as_bool()
        } {
            if let Some(i) = (msg.wParam.0).checked_sub(BASE as usize) {
                if self.active.get(i) == Some(&true) {
                    return Some(LENGTHS[i]);
                }
            }
        }
        None
    }
}
impl Drop for Registered {
    fn drop(&mut self) {
        self.release();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_and_multiple() {
        let mut keys = initial(30);
        assert_eq!(keys.map(Key::label), ["F8", "—", "—", "—"]);
        assert_eq!(capacity(&keys, 30), 30);
        keys[1] = Key {
            code: 0x78,
            mods: 0,
        };
        assert_eq!(capacity(&keys, 30), 60);
        assert!(valid(&keys));
        keys[2] = keys[1];
        assert!(!valid(&keys));
        keys[2].mods = 2;
        assert!(valid(&keys));
        assert_eq!(keys[2].label(), "Ctrl+F9");
        assert_eq!(capacity(&keys, 120), 120);
        assert!(!Key { code: 65, mods: 0 }.valid());
    }
    #[test]
    #[ignore = "Needs an interactive Windows desktop with available hotkeys"]
    fn routes_windows_messages() {
        use windows::Win32::System::Threading::GetCurrentThreadId;
        let mut reg = Registered::default();
        let keys = [
            Key {
                code: 0x85,
                mods: 6,
            },
            Key {
                code: 0x86,
                mods: 6,
            },
            Key::default(),
            Key::default(),
        ];
        reg.register(&keys);
        assert_eq!(reg.active, [true, true, false, false]);
        for (i, n) in [30, 60].into_iter().enumerate() {
            unsafe {
                PostThreadMessageW(
                    GetCurrentThreadId(),
                    WM_HOTKEY,
                    windows::Win32::Foundation::WPARAM(BASE as usize + i),
                    windows::Win32::Foundation::LPARAM(0),
                )
                .unwrap();
            }
            assert_eq!(reg.poll(), Some(n));
        }
        reg.release();
        assert_eq!(reg.active, [false; 4]);
    }
}
