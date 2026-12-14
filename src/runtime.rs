use anyhow::{ensure, Context, Result};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};
use windows::core::w;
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
pub fn digest(bytes: &[u8]) -> Result<String> {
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
pub fn tool(name: &str) -> Result<Command> {
    let root = std::env::var_os("SystemRoot").context("Windows folder missing")?;
    let mut cmd = Command::new(PathBuf::from(root).join("System32").join(name));
    cmd.creation_flags(0x08000000);
    Ok(cmd)
}
pub struct Temp(pub PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn temp(root: &Path) -> Result<Temp> {
    let path = root.join(format!(
        ".fynroll-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir(&path)?;
    Ok(Temp(path))
}
pub fn download(url: &str, dest: &Path, limit: u64) -> Result<()> {
    let status = tool("curl.exe")?
        .args([
            "-q",
            "--silent",
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--connect-timeout",
            "10",
            "--max-time",
            "300",
            "--max-filesize",
            &limit.to_string(),
            "--output",
        ])
        .arg(dest)
        .arg(url)
        .status()?;
    ensure!(
        status.success() && fs::metadata(dest)?.len() <= limit,
        "GitHub download failed. Check your connection."
    );
    Ok(())
}
const ZIP: &str = "ffmpeg-9.1-essentials_build.zip";
const FILE: &str = "ffmpeg-9.1-essentials_build/bin/ffmpeg.exe";
pub const NAME: &str = "Fynroll-ffmpeg-9.1.exe";
pub const HASH: &str = "ed8f66cb877087a96f5bbb40a2944f0e764f2ad8870d5cb647360d912e62bc07";
pub fn encoder() -> Result<PathBuf> {
    let root = std::env::current_dir()?;
    let exe = root.join(NAME);
    if !exe.exists() {
        let stage = temp(&root)?;
        let zip = stage.0.join("engine.zip");
        if root.join(ZIP).exists() {
            fs::copy(root.join(ZIP), &zip)?;
        } else {
            download(
                &format!("https://github.com/GyanD/codexffmpeg/releases/download/9.1/{ZIP}"),
                &zip,
                125_000_000,
            )?;
        }
        ensure!(
            fs::metadata(&zip)?.len() == 119467219
                && digest(&fs::read(&zip)?)?
                    == "b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd",
            "Unexpected FFmpeg archive"
        );
        ensure!(
            tool("tar.exe")?
                .arg("-xf")
                .arg(&zip)
                .arg("-C")
                .arg(&stage.0)
                .arg(FILE)
                .status()?
                .success(),
            "Could not unpack FFmpeg."
        );
        fs::rename(stage.0.join(FILE), &exe)?;
    }
    ensure!(
        fs::metadata(&exe)?.len() == 110590976 && digest(&fs::read(&exe)?)? == HASH,
        "FFmpeg verification failed. Move the damaged encoder out of this folder and restart."
    );
    Ok(exe)
}
