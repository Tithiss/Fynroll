$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot/.."
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=Build$([char]31)--remap-path-prefix=$PWD=Project$([char]31)-Clink-arg=/PDBALTPATH:%_PDB%"
if (!$env:CARGO_TARGET_DIR) {$env:CARGO_TARGET_DIR="$PWD/target"}
cargo test --locked --release --bin setup
if ($LASTEXITCODE) {throw 'Setup tests failed'}
cargo build --locked --release --bins
if ($LASTEXITCODE) {throw 'Build failed'}
& "$PSScriptRoot/notices.ps1"
$stage = "$env:CARGO_TARGET_DIR/stage-$([guid]::NewGuid())"
New-Item -ItemType Directory -Path $stage | Out-Null
New-Item -ItemType Directory -Path dist -Force | Out-Null
$docs = @('LICENSE','NOTICE.md','PRIVACY.md','SECURITY.md','START-HERE.txt','THIRD_PARTY_NOTICES.txt')
$source = @('Cargo.lock','Cargo.toml','brand.rs','build.rs','src','vendor','scripts','docs','.github','.gitignore','README.md','RELEASING.md','CHANGELOG.md','CONTRIBUTING.md','CODE_OF_CONDUCT.md') + $docs
tar.exe -a -cf "$stage/Source.zip" @source
if ($LASTEXITCODE) {throw 'Source archive failed'}
Copy-Item -LiteralPath $docs -Destination $stage
Copy-Item "$env:CARGO_TARGET_DIR/release/fynroll.exe" "$stage/Fynroll.exe"
Copy-Item "$env:CARGO_TARGET_DIR/release/setup.exe" "$stage/Setup.exe"
$files = @('Fynroll.exe','Setup.exe','Source.zip') + $docs
tar.exe -a -cf dist/Fynroll-Windows.zip -C $stage @files
if ($LASTEXITCODE) {throw 'Package failed'}
$hash = (Get-FileHash dist/Fynroll-Windows.zip -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -Encoding ascii dist/SHA256SUMS.txt "$hash  Fynroll-Windows.zip"
