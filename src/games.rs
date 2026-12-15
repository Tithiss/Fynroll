use std::{cell::RefCell, collections::HashMap, path::Path};
use windows::{
    core::HSTRING,
    Win32::{Foundation::HWND, Storage::FileSystem::*, UI::WindowsAndMessaging::*},
};

pub fn exe(id: &str) -> &str {
    id.trim_start_matches('[').split("]: ").next().unwrap_or(id)
}
fn stem(name: &str) -> &str {
    if name.to_ascii_lowercase().ends_with(".exe") {
        &name[..name.len() - 4]
    } else {
        name
    }
}
pub fn known(name: &str) -> Option<&'static str> {
    Some(match stem(name).to_ascii_lowercase().as_str() {
        "robloxplayerbeta" | "robloxplayer" | "roblox" => "Roblox",
        "fortniteclient-win64-shipping" => "Fortnite",
        "valorant-win64-shipping" => "VALORANT",
        "cs2" => "Counter-Strike 2",
        "csgo" => "Counter-Strike: Global Offensive",
        "gta5" | "gta5_enhanced" => "Grand Theft Auto V",
        "gta6" => "Grand Theft Auto VI",
        "rdr2" => "Red Dead Redemption 2",
        "minecraft.windows" | "minecraft" => "Minecraft",
        "rocketleague" => "Rocket League",
        "r5apex" | "r5apex_dx12" => "Apex Legends",
        "rainbowsix" | "rainbowsix_dx11" | "rainbowsix_vulkan" => "Rainbow Six Siege",
        "league of legends" => "League of Legends",
        "overwatch" => "Overwatch 2",
        "eldenring" => "Elden Ring",
        "cyberpunk2077" => "Cyberpunk 2077",
        "ts4_x64" => "The Sims 4",
        "dota2" => "Dota 2",
        "terraria" => "Terraria",
        "rustclient" => "Rust",
        "tlauncher-game" => "Minecraft",
        "helldivers2" => "Helldivers 2",
        "destiny2" => "Destiny 2",
        "warframe.x64" => "Warframe",
        "thefinals" | "discovery-win64-shipping" => "THE FINALS",
        "eurosimulator2" | "eurotrucks2" => "Euro Truck Simulator 2",
        "genshinimpact" => "Genshin Impact",
        "starrail" => "Honkai: Star Rail",
        "forzahorizon5" => "Forza Horizon 5",
        "witcher3" => "The Witcher 3",
        "deadbydaylight-win64-shipping" => "Dead by Daylight",
        "bf2042" => "Battlefield 2042",
        "palworld-win64-shipping" | "pal-win64-shipping" => "Palworld",
        "baldursgate3" | "bg3" | "bg3_dx11" => "Baldur's Gate 3",
        "among us" => "Among Us",
        "fallguys_client_game" => "Fall Guys",
        "stardew valley" => "Stardew Valley",
        _ => return None,
    })
}
pub fn friendly(name: &str) -> String {
    if let Some(n) = known(name) {
        return n.into();
    }
    let base = stem(name);
    let lower = base.to_ascii_lowercase();
    for suffix in ["-win64-shipping", "-win32-shipping", "_x64", "-x64"] {
        if lower.ends_with(suffix) && base.len() > suffix.len() {
            return base[..base.len() - suffix.len()].replace('_', " ");
        }
    }
    base.replace('_', " ")
}
fn product(path: &str) -> Option<String> {
    unsafe {
        let file = HSTRING::from(path);
        let size = GetFileVersionInfoSizeW(&file, None);
        if size == 0 || size > 4_000_000 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&file, 0, size, data.as_mut_ptr().cast()).ok()?;
        let mut ptr = std::ptr::null_mut();
        let mut count = 0;
        let mut language = "040904b0".to_owned();
        if VerQueryValueW(
            data.as_ptr().cast(),
            &HSTRING::from(r"\VarFileInfo\Translation"),
            &mut ptr,
            &mut count,
        )
        .as_bool()
            && count >= 4
            && !ptr.is_null()
        {
            let pair = std::ptr::read_unaligned(ptr.cast::<[u16; 2]>());
            language = format!("{:04x}{:04x}", pair[0], pair[1]);
        }
        for field in ["ProductName", "FileDescription"] {
            let query = HSTRING::from(format!(r"\StringFileInfo\{language}\{field}"));
            if VerQueryValueW(data.as_ptr().cast(), &query, &mut ptr, &mut count).as_bool()
                && !ptr.is_null()
                && (2..=128).contains(&count)
            {
                let raw = std::slice::from_raw_parts(ptr.cast::<u16>(), count as usize);
                let s = String::from_utf16_lossy(raw)
                    .trim_end_matches('\0')
                    .trim()
                    .to_owned();
                if !s.is_empty()
                    && !s.contains(['\r', '\n', '\0'])
                    && !matches!(
                        s.to_ascii_lowercase().as_str(),
                        "unreal engine"
                            | "unreal engine 4"
                            | "unreal engine 5"
                            | "unity"
                            | "microsoft® windows® operating system"
                            | "game"
                            | "shipping"
                    )
                {
                    return Some(s);
                }
            }
        }
        None
    }
}
fn classify(path: &str, title: &str) -> (String, bool) {
    let file = path.rsplit('\\').next().unwrap_or(path);
    if let Some(name) = known(file) {
        return (name.into(), true);
    }
    let lower = path.to_ascii_lowercase();
    let base = stem(file).to_ascii_lowercase();
    if matches!(base.as_str(), "java" | "javaw")
        && title.to_ascii_lowercase().starts_with("minecraft")
    {
        return ("Minecraft".into(), true);
    }
    if base.starts_with("fivem_") && base.ends_with("_gtaprocess") {
        return ("FiveM".into(), true);
    }
    let helper = [
        "launcher",
        "crashreport",
        "updater",
        "unins",
        "editor",
        "helper",
        "setup",
        "anticheat",
        "benchmark",
        "wallpaper",
        "steamweb",
        "overlay",
    ]
    .iter()
    .any(|s| base.contains(s));
    let steam = lower.contains(r"\steamapps\common\");
    let game = !helper
        && (steam
            || base.ends_with("-win64-shipping")
            || base.ends_with("-win32-shipping")
            || lower.contains(r"\xboxgames\")
            || Path::new(path).parent().is_some_and(|p| {
                p.join("UnityPlayer.dll").is_file()
                    && p.join(format!("{}_Data", stem(file))).is_dir()
            }));
    let name = product(path)
        .filter(|s| !s.eq_ignore_ascii_case(file))
        .unwrap_or_else(|| friendly(file));
    (name, game)
}
thread_local! {static CACHE:RefCell<HashMap<String,(String,bool)>>=RefCell::new(HashMap::new());}
pub fn describe(path: &str, title: &str) -> (String, bool) {
    let key = if path.to_ascii_lowercase().ends_with("javaw.exe")
        || path.to_ascii_lowercase().ends_with("java.exe")
    {
        return classify(path, title);
    } else {
        path
    };
    CACHE.with(|cache| {
        let mut items = cache.borrow_mut();
        if let Some(info) = items.get(key) {
            return info.clone();
        }
        if items.len() >= 256 {
            items.clear();
        }
        let info = classify(path, title);
        items.insert(key.to_owned(), info.clone());
        info
    })
}
#[derive(Clone, Debug)]
pub struct Game {
    pub handle: usize,
    pub pid: u32,
    pub id: String,
    pub name: String,
}
impl Game {
    pub fn alive(&self) -> bool {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(HWND(self.handle as _), Some(&mut pid));
            pid == self.pid
        }
    }
}
pub fn foreground(custom: &[String]) -> Option<Game> {
    identify(unsafe { GetForegroundWindow() }, custom)
}
pub fn identify(h: HWND, custom: &[String]) -> Option<Game> {
    unsafe {
        if h.0.is_null()
            || !IsWindowVisible(h).as_bool()
            || IsIconic(h).as_bool()
            || GetWindowLongW(h, GWL_EXSTYLE) & WS_EX_TOOLWINDOW.0 as i32 != 0
        {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == std::process::id() {
            return None;
        }
        let path = crate::engine::process_path(pid)?;
        let mut buf = [0u16; 1024];
        let len = GetWindowTextW(h, &mut buf);
        if len <= 0 {
            return None;
        }
        let title = String::from_utf16_lossy(&buf[..len as usize]);
        let (name, game) = describe(&path, &title);
        let file = path.rsplit('\\').next()?;
        if !game && !custom.iter().any(|s| s.eq_ignore_ascii_case(file)) {
            return None;
        }
        Some(Game {
            handle: h.0 as usize,
            pid,
            id: format!("[{file}]: {title}"),
            name,
        })
    }
}
#[derive(Default)]
pub struct Follow {
    pub active: Option<Game>,
    candidate: Option<(usize, u32)>,
}
impl Follow {
    pub fn update(&mut self, front: Option<Game>, alive: bool) -> bool {
        let key = front.as_ref().map(|g| (g.handle, g.pid));
        let stable = key.is_some() && key == self.candidate;
        self.candidate = key;
        if stable && key != self.active.as_ref().map(|g| (g.handle, g.pid)) {
            self.active = front;
            return true;
        }
        if !alive && self.active.is_some() {
            self.active = None;
            return true;
        }
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detection() {
        assert_eq!(friendly("RobloxPlayerBeta.exe"), "Roblox");
        assert_eq!(friendly("robloxplayerbeta"), "Roblox");
        assert!(!classify("RobloxPlayerLauncherBeta.exe", "").1);
        assert!(classify("Minecraft.Windows.exe", "").1);
        assert!(!classify("msedge.exe", "Roblox").1);
        assert!(!classify(r"C:\steamapps\common\Game\Launcher.exe", "").1);
        assert!(classify(r"C:\steamapps\common\Game\Play.exe", "").1);
        assert!(classify("javaw.exe", "Minecraft 1.21").1);
        assert!(!classify("javaw.exe", "Other").1);
    }
    #[test]
    fn alt_tab_keeps_game() {
        let mut f = Follow::default();
        let g = |n| {
            Some(Game {
                handle: n,
                pid: 8,
                id: "game".into(),
                name: "game".into(),
            })
        };
        assert!(!f.update(g(1), false));
        assert!(f.update(g(1), false));
        assert!(!f.update(None, true));
        assert_eq!(f.active.as_ref().unwrap().handle, 1);
        assert!(!f.update(g(2), true));
        assert!(f.update(g(2), true));
        assert!(f.update(None, false));
        assert!(f.active.is_none());
    }
}
