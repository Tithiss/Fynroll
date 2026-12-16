use super::*;
use anyhow::{ensure, Result};
use std::path::Path;
use windows::{
    core::{w, Interface, HSTRING},
    Win32::{System::Com::*, UI::Shell::*},
};
const ARG: &str = "--background";
pub fn background() -> bool {
    std::env::args_os().skip(1).any(|s| s == ARG)
}
fn shortcut() -> Result<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Startup, KF_FLAG_DEFAULT, None)?;
        use std::os::windows::ffi::OsStringExt;
        let path = PathBuf::from(std::ffi::OsString::from_wide(p.as_wide()));
        CoTaskMemFree(Some(p.0.cast()));
        Ok(path.join("Fynroll Replay.lnk"))
    }
}
fn configure(path: &Path, target: &Path, set: Option<bool>) -> Result<bool> {
    configure_link(path, target, set, ARG)
}
fn configure_link(
    path: &Path,
    target: &Path,
    set: Option<bool>,
    args_expected: &str,
) -> Result<bool> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        struct Com;
        impl Drop for Com {
            fn drop(&mut self) {
                unsafe { CoUninitialize() }
            }
        }
        let _guard = Com;
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file: IPersistFile = link.cast()?;
        let name = HSTRING::from(path.as_os_str());
        let exists = path.try_exists()?;
        if exists {
            file.Load(&name, STGM_READ)?;
            let mut dest = [0; 1024];
            let mut args = [0; 256];
            link.GetPath(&mut dest, std::ptr::null_mut(), 0)?;
            link.GetArguments(&mut args)?;
            let decode = |s: &[u16]| String::from_utf16_lossy(s.split(|c| *c == 0).next().unwrap());
            ensure!(
                decode(&args) == args_expected && Path::new(&decode(&dest)) == target,
                "The startup shortcut belongs to another copy of Flick."
            );
        }
        match set {
            Some(true) if !exists => {
                link.SetPath(&HSTRING::from(target.as_os_str()))?;
                link.SetArguments(&HSTRING::from(args_expected))?;
                link.SetWorkingDirectory(&HSTRING::from(target.parent().unwrap().as_os_str()))?;
                link.SetDescription(w!("Start Flick in the system tray"))?;
                file.Save(&name, true)?;
            }
            Some(false) if exists => std::fs::remove_file(path)?,
            _ => {}
        }
        Ok(path.try_exists()?)
    }
}
pub fn retire_old_link(dir: &Path, target: &Path) {
    if matches!(
        configure_link(&dir.join("Flick by Tithiss.lnk"), target, None, ""),
        Ok(true)
    ) {
        let _ = configure_link(&dir.join("Fynroll.lnk"), target, Some(false), "");
    }
}
pub fn remove_owned() {
    if let (Ok(path), Ok(target)) = (shortcut(), std::env::current_exe()) {
        let _ = configure(&path, &target, Some(false));
    }
}
pub struct Startup {
    enabled: bool,
    error: String,
}
impl Startup {
    pub fn load() -> Self {
        let mut s = Self {
            enabled: false,
            error: String::new(),
        };
        s.change(None);
        s
    }
    fn change(&mut self, set: Option<bool>) {
        let result = (|| {
            configure(
                &shortcut()?,
                &std::env::current_dir()?.join("Fynroll.exe"),
                set,
            )
        })();
        match result {
            Ok(b) => {
                self.enabled = b;
                self.error.clear();
            }
            Err(e) => self.error = format!("Startup shortcut unavailable. {e}"),
        }
    }
    pub fn panel(&mut self, ui: &mut Ui) {
        Frame::new()
            .fill(PANEL)
            .corner_radius(16)
            .inner_margin(22)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(text("Start with Windows", 18., WHITE).font(bold(18.)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (r, res) = ui.allocate_exact_size(vec2(45., 25.), Sense::click());
                        if res
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("Launch in the system tray at sign-in")
                            .clicked()
                        {
                            self.change(Some(!self.enabled));
                        }
                        let t = ui.ctx().animate_bool(ui.id().with("startup"), self.enabled);
                        ui.painter().rect_filled(
                            r,
                            13.,
                            if self.enabled {
                                GREEN
                            } else {
                                Color32::from_gray(74)
                            },
                        );
                        ui.painter().circle_filled(
                            r.left_center() + vec2(12.5 + 20. * t, 0.),
                            9.,
                            if self.enabled { BG } else { WHITE },
                        );
                    });
                });
                ui.label(text(
                    "Open in the system tray at sign-in and start replay with your saved settings.",
                    14.,
                    DIM,
                ));
                if !self.error.is_empty() {
                    ui.label(text(&self.error, 13., Color32::LIGHT_RED));
                }
            });
        ui.add_space(12.);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_upgrade() {
        let d = crate::runtime::temp(&std::env::temp_dir()).unwrap();
        let old = d.0.join("Fynroll.lnk");
        let target = std::env::current_exe().unwrap();
        configure_link(&old, &target, Some(true), "").unwrap();
        retire_old_link(&d.0, &target);
        assert!(old.exists());
        configure_link(&d.0.join("Flick by Tithiss.lnk"), &target, Some(true), "").unwrap();
        retire_old_link(&d.0, &target.with_file_name("other.exe"));
        assert!(old.exists());
        retire_old_link(&d.0, &target);
        assert!(!old.exists());
    }
    #[test]
    fn shortcut_round_trip() {
        let path =
            std::env::temp_dir().join(format!("Fynroll startup test {}.lnk", std::process::id()));
        let target = std::env::current_exe().unwrap();
        assert!(!configure(&path, &target, None).unwrap());
        assert!(configure(&path, &target, Some(true)).unwrap());
        assert!(configure(&path, &target, None).unwrap());
        assert!(configure(&path, &target.with_file_name("other.exe"), Some(false)).is_err());
        assert!(!configure(&path, &target, Some(false)).unwrap());
    }
}
