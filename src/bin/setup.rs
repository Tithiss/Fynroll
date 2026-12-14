#![windows_subsystem = "windows"]
// No OBS linkage in this executable. Use only a verified official upstream ZIP.
use anyhow::{ensure, Context, Result};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};
use windows::{
    core::{w, HSTRING},
    Win32::UI::WindowsAndMessaging::*,
};
const ARCHIVE: &str = "OBS-Studio-32.1.0-Windows-x64.zip";
const URL:&str="https://github.com/obsproject/obs-studio/releases/download/32.1.0/OBS-Studio-32.1.0-Windows-x64.zip";
const DIGEST: &str = "7c742f250dc1355ca4a7ccfbcd07a1b63f53ea46f4e052bce2426d8d324ee90d";
const MODULES: [&str; 5] = [
    "obs-ffmpeg",
    "obs-nvenc",
    "obs-x264",
    "win-wasapi",
    "win-capture",
];
const CORE: [&str; 18] = [
    "obs.dll",
    "obs-ffmpeg-mux.exe",
    "obs-nvenc-test.exe",
    "libobs-d3d11.dll",
    "libobs-winrt.dll",
    "avcodec-61.dll",
    "avdevice-61.dll",
    "avfilter-10.dll",
    "avformat-61.dll",
    "avutil-59.dll",
    "swresample-5.dll",
    "swscale-8.dll",
    "srt.dll",
    "librist.dll",
    "libx264-164.dll",
    "w32-pthreads.dll",
    "zlib.dll",
    "libcurl.dll",
];
#[link(name = "crypt32")]
extern "system" {
    fn CryptHashCertificate2(
        alg: *const u16,
        flags: u32,
        reserved: usize,
        bytes: *const u8,
        len: u32,
        result: *mut u8,
        size: *mut u32,
    ) -> i32;
}
fn digest(bytes: &[u8]) -> Result<String> {
    let mut hash = [0; 32];
    let mut len = 32;
    ensure!(
        unsafe {
            CryptHashCertificate2(
                w!("SHA256").as_ptr(),
                0,
                0,
                bytes.as_ptr(),
                bytes.len().try_into()?,
                hash.as_mut_ptr(),
                &mut len,
            )
        } != 0
            && len == 32,
        "SHA-256 unavailable"
    );
    Ok(hash.iter().map(|b| format!("{b:02x}")).collect())
}
fn message(s: &str, flags: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(None, &HSTRING::from(s), w!("Fynroll setup"), flags) }
}
fn tool(name: &str) -> Result<Command> {
    let root = std::env::var_os("SystemRoot").context("Windows folder missing")?;
    let mut cmd = Command::new(PathBuf::from(root).join("System32").join(name));
    cmd.creation_flags(0x08000000);
    Ok(cmd)
}
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn copy_dir(src: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for file in fs::read_dir(src)? {
        let file = file?;
        let dest = to.join(file.file_name());
        if file.file_type()?.is_dir() {
            copy_dir(&file.path(), &dest)?;
        } else {
            fs::copy(file.path(), dest)?;
        }
    }
    Ok(())
}
fn install(dir: &Path, src: Option<&Path>) -> Result<()> {
    let path = dir.join(format!(".setup-{}", std::process::id()));
    fs::create_dir(&path)?;
    let stage = Temp(path);
    let zip = stage.0.join("runtime.zip");
    if let Some(local) = src {
        fs::copy(local, &zip)?;
    } else {
        let status = tool("curl.exe")?
            .args([
                "-q",
                "--fail",
                "--location",
                "--proto",
                "=https",
                "--max-time",
                "600",
                "--output",
            ])
            .arg(&zip)
            .arg(URL)
            .status()?;
        ensure!(
            status.success(),
            "Could not download OBS. See START-HERE.txt for offline setup."
        );
    }
    ensure!(
        fs::metadata(&zip)?.len() < 300_000_000 && digest(&fs::read(&zip)?)? == DIGEST,
        "Archive verification failed. Get the exact official 32.1.0 Windows x64 ZIP."
    );
    let mut cmd = tool("tar.exe")?;
    cmd.arg("-xf")
        .arg(&zip)
        .arg("-C")
        .arg(&stage.0)
        .arg("data/libobs");
    for name in CORE {
        cmd.arg(format!("bin/64bit/{name}"));
    }
    for name in MODULES {
        cmd.arg(format!("obs-plugins/64bit/{name}.dll"));
        if name != "win-capture" {
            cmd.arg(format!("data/obs-plugins/{name}"));
        }
    }
    ensure!(
        cmd.status()?.success(),
        "Could not unpack the verified ZIP."
    );
    fs::create_dir_all(dir.join("modules"))?;
    for name in CORE {
        fs::copy(stage.0.join("bin/64bit").join(name), dir.join(name))?;
    }
    for name in MODULES {
        let dll = format!("{name}.dll");
        fs::copy(
            stage.0.join("obs-plugins/64bit").join(&dll),
            dir.join("modules").join(dll),
        )?;
        if name != "win-capture" {
            copy_dir(
                &stage.0.join("data/obs-plugins").join(name),
                &dir.join("data").join(name),
            )?;
        }
    }
    copy_dir(&stage.0.join("data/libobs"), &dir.join("data/libobs"))?;
    Ok(())
}
fn run() -> Result<()> {
    let here = std::env::current_exe()?.parent().unwrap().to_owned();
    ensure!(
        here.join("Fynroll.exe").is_file(),
        "Extract the full ZIP before running Setup."
    );
    let archive = here.join(ARCHIVE);
    let local = archive.is_file();
    let info = if local {
        "Use the official OBS ZIP beside Setup.exe?"
    } else {
        "Download the official OBS Studio 32.1.0 ZIP from GitHub (about 185 MB)?"
    };
    if message(&format!("{info}\n\nFynroll verifies the archive and extracts only the recording components here. No system installation. Close Fynroll first.\n\nSetup can take a few minutes. Wait for the completion message."),MB_OKCANCEL|MB_ICONINFORMATION)!=IDOK{return Ok(())}
    install(&here, local.then_some(archive.as_path()))?;
    if message("Setup complete. Open Fynroll now?\n\nOpening starts replay capture with your saved settings. First use captures your main display and PC sound. The microphone defaults to off. Quit from the tray to stop.",MB_YESNO|MB_ICONINFORMATION)==IDYES{
 Command::new(here.join("Fynroll.exe")).current_dir(&here).spawn()?;
 }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        message(&format!("Setup failed.\n\n{e:#}"), MB_ICONERROR | MB_OK);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sha256() {
        assert_eq!(
            digest(b"abc").unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
    #[test]
    fn install_verified_archive() {
        if let Some(src) = std::env::var_os("TEST_OBS_ARCHIVE") {
            let root = PathBuf::from(std::env::var_os("TEST_OBS_TARGET").unwrap());
            fs::create_dir(&root).unwrap();
            install(&root, Some(Path::new(&src))).unwrap();
            assert!(root.join("obs.dll").is_file() && root.join("modules/obs-x264.dll").is_file());
        }
    }
}
