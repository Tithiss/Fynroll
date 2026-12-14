mod brand;
fn main() {
    resources();
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    println!("cargo:rustc-env=FYNROLL_BUILD={id}");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=Cargo.toml");
}

fn resources() {
    use std::{env, fs, path::PathBuf, process::Command};
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    brand::generate(&out);
    let v = env::var("CARGO_PKG_VERSION").unwrap();
    let nums = v.replace(".", ",");
    let rc = format!(
        r#"1 ICON "Fynroll.ico"
1 VERSIONINFO
FILEVERSION {nums},0
PRODUCTVERSION {nums},0
FILEOS 0x40004
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "FileDescription", "Fynroll - Instant Replay\0"
   VALUE "FileVersion", "{v}\0"
   VALUE "ProductName", "Fynroll\0"
   VALUE "ProductVersion", "{v}\0"
   VALUE "OriginalFilename", "Fynroll.exe\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#
    );
    fs::write(out.join("Fynroll.rc"), &rc).unwrap();
    fs::write(
        out.join("Setup.rc"),
        rc.replace("Fynroll.exe", "Setup.exe")
            .replace("Instant Replay", "Setup"),
    )
    .unwrap();
    let kit = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let tool = env::var_os("RC")
        .map(PathBuf::from)
        .or_else(|| {
            fs::read_dir(kit)
                .ok()?
                .flatten()
                .map(|d| d.path().join("x64/rc.exe"))
                .filter(|p| p.exists())
                .max()
        })
        .unwrap_or("rc.exe".into());
    for (bin, name) in [("fynroll", "Fynroll"), ("setup", "Setup")] {
        assert!(Command::new(&tool)
            .current_dir(&out)
            .arg("/nologo")
            .arg(format!("{name}.rc"))
            .status()
            .expect("Windows SDK resource compiler")
            .success());
        println!(
            "cargo:rustc-link-arg-bin={bin}={}",
            out.join(format!("{name}.res")).display()
        );
    }
    println!("cargo:rerun-if-changed=brand.rs");
}
