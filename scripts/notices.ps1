$ErrorActionPreference = 'Stop'
$json = cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc
if ($LASTEXITCODE) {throw 'Cannot read dependency graph'}
$packages = ($json | ConvertFrom-Json).packages
$out = [Text.StringBuilder]::new()
function AddNotice($s) { [void]$out.AppendLine($s) }
AddNotice "Fynroll | Windows x64 dependency notices including build tools"
AddNotice "See LICENSE for Fynroll. Upstream components retain their own licenses."
AddNotice "FFmpeg 9.1 is fetched separately from https://github.com/GyanD/codexffmpeg/releases/tag/9.1"
AddNotice "FFmpeg source https://github.com/FFmpeg/FFmpeg/commit/74e4393595"
$apache = Join-Path (Split-Path ($packages | Where-Object name -eq 'anyhow').manifest_path) 'LICENSE-APACHE'
$boost = Join-Path (Split-Path ($packages | Where-Object name -eq 'error-code').manifest_path) 'LICENSE'
foreach ($p in ($packages | Sort-Object name,version)) {
 if ($p.name -eq 'fynroll') {continue}
 $dir = Split-Path $p.manifest_path
 AddNotice ("`n--- {0} {1} | {2} | {3} ---" -f $p.name,$p.version,$p.license,$p.repository)
 $files = @(Get-ChildItem -LiteralPath $dir -File | Where-Object Name -Match '^(LICEN|COPYING|NOTICE)')
 if (!$files.Count) {
  $files = switch -Regex ($p.name) {
   '^(ecolor|egui.*|emath|epaint.*)$' {Get-Item vendor/eframe/LICENSE-MIT}
   '^(gl_generator|khronos_api|profiling)$' {Get-Item $apache}
   '^clipboard-win$' {Get-Item $boost}
   default {throw "License review required for $($p.name)"}
  }
 }
 if ($p.name -eq 'epaint_default_fonts') {$files = @($files) + @(Get-ChildItem "$dir/fonts/*.txt")}
 foreach ($f in $files) {AddNotice $f.Name; AddNotice ([IO.File]::ReadAllText($f.FullName))}
}
[IO.File]::WriteAllText("$PWD\THIRD_PARTY_NOTICES.txt",$out.ToString())

