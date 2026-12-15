$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot/.."
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=Build$([char]31)--remap-path-prefix=$PWD=Project$([char]31)-Ctarget-feature=+crt-static$([char]31)-Clink-arg=/PDBALTPATH:%_PDB%"
if (!$env:CARGO_TARGET_DIR) {$env:CARGO_TARGET_DIR="$PWD/target"}
cargo test --locked --release --bin fynroll
if ($LASTEXITCODE) {throw 'Fynroll tests failed'}
cargo build --locked --release --bins
if ($LASTEXITCODE) {throw 'Build failed'}
& "$PSScriptRoot/notices.ps1"
$stage = "$env:CARGO_TARGET_DIR/stage-$([guid]::NewGuid())"
New-Item -ItemType Directory -Path $stage | Out-Null
New-Item -ItemType Directory -Path dist -Force | Out-Null
$docs = @('CHANGELOG.md','LICENSE','NOTICE.md','PRIVACY.md','SECURITY.md','START-HERE.txt','THIRD_PARTY_NOTICES.txt')
$source = @('Cargo.lock','Cargo.toml','brand.rs','build.rs','src','vendor','scripts','docs','.github','.gitignore','README.md','RELEASING.md','CONTRIBUTING.md','CODE_OF_CONDUCT.md') + $docs
tar.exe -a -cf "$stage/Source.zip" @source
if ($LASTEXITCODE) {throw 'Source archive failed'}
Copy-Item -LiteralPath $docs -Destination $stage
Copy-Item "$env:CARGO_TARGET_DIR/release/fynroll.exe" "$stage/Fynroll.exe"
$files = @('Fynroll.exe','Source.zip') + $docs
tar.exe -a -cf dist/Fynroll-Windows.zip -C $stage @files
if ($LASTEXITCODE) {throw 'Package failed'}
$ErrorActionPreference='Stop'
$root=Join-Path $env:CARGO_TARGET_DIR 'inno-6.7.4'
$compiler=Join-Path $root 'ISCC.exe'
if (!(Test-Path -LiteralPath $compiler)) {
    $inno=Join-Path $env:CARGO_TARGET_DIR 'innosetup-6.7.4.exe'
    Invoke-WebRequest -UseBasicParsing 'https://github.com/jrsoftware/issrc/releases/download/is-6_7_4/innosetup-6.7.4.exe' -OutFile $inno
    if ((Get-FileHash $inno).Hash -ne 'a549929319f9120716677c685535ca4671e4b937b5fdc87e2585f32d8eb30e8c') { throw 'Compiler checksum mismatch' }
    $process=Start-Process -FilePath $inno -WindowStyle Hidden -Wait -PassThru -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /PORTABLE=1 /DIR=`"$root`""
    if ($process.ExitCode -ne 0) {throw 'Compiler preparation failed'}
}
$version=(Get-Item "$stage/Fynroll.exe").VersionInfo.ProductVersion
Set-Content -Encoding ascii "$stage/installed.flag" "Fynroll for Windows"
& $compiler "/DStage=$stage" "/DVersion=$version" "/O$PWD/dist" "$PWD/scripts/Fynroll.iss"
if ($LASTEXITCODE) {throw 'Installer compilation failed'}
@('Fynroll-Setup.exe','Fynroll-Windows.zip') | ForEach-Object {
  $hash=(Get-FileHash "dist/$_" -Algorithm SHA256).Hash.ToLowerInvariant()
  "$hash  $_"
} | Set-Content -Encoding ascii dist/SHA256SUMS.txt
# The staging directory contains a runnable copy. Keep only the packaged outputs.
if ((Split-Path -Leaf $stage) -match '^stage-[0-9a-f-]{36}$' -and (Resolve-Path -LiteralPath (Split-Path -Parent $stage)).Path -eq (Resolve-Path -LiteralPath $env:CARGO_TARGET_DIR).Path) {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
