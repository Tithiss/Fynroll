$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'This installation test is for disposable GitHub-hosted runners only.'
}
$root = "$env:LOCALAPPDATA\Programs\Fynroll"
$videos = Join-Path ([Environment]::GetFolderPath('MyVideos','Create')) 'Fynroll'
$preferences = "$env:LOCALAPPDATA\Fynroll"
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs','Create')) 'Flick by Tithiss.lnk'
$old = "$env:RUNNER_TEMP\Portable Fynroll"
foreach ($path in @($root,$videos,$preferences,$shortcut,$old)) {
    if (Test-Path -LiteralPath $path) {throw "Test requires an empty profile at $path"}
}
New-Item -ItemType Directory -Path "$old\Clips" -Force | Out-Null
Copy-Item target/release/fynroll.exe "$old\Fynroll.exe"
Set-Content "$old\Clips\Demo.mp4" 'recording fixture'
Set-Content "$old\Clips\Demo.txt" 'original'
Set-Content "$old\view.json" '[false,0]'
function Invoke-InstallerTestProcess($exe, $options) {
    $result = Start-Process -FilePath $exe -WindowStyle Hidden -ArgumentList $options -Wait -PassThru
    if ($result.ExitCode -ne 0) {throw "Process failed: $exe ($($result.ExitCode))"}
}
$arguments = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /TASKS=import /PORTABLE="' + $old + '"'
Invoke-InstallerTestProcess "$PWD\dist\Fynroll-Setup.exe" $arguments
foreach ($path in @($shortcut,"$root\Fynroll.exe","$root\installed.flag","$root\unins000.exe","$root\Fynroll-ffmpeg-9.1.exe","$videos\Demo.mp4","$videos\Demo.txt","$preferences\view.json")) {
    if (!(Test-Path -LiteralPath $path)) {throw "Missing $path"}
}
if ((Get-FileHash "$root\Fynroll.exe").Hash -ne (Get-FileHash target/release/fynroll.exe).Hash) {throw 'App mismatch'}
Set-Content "$preferences\view.json" '[true,1]'
Invoke-InstallerTestProcess "$PWD\dist\Fynroll-Setup.exe" $arguments
Invoke-InstallerTestProcess "$root\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
foreach ($path in @($shortcut,"$root\Fynroll.exe","$root\Fynroll-ffmpeg-9.1.exe")) {
    if (Test-Path -LiteralPath $path) {throw "Not uninstalled: $path"}
}
if ((Get-Content "$preferences\view.json") -ne '[true,1]' -or
    (Get-FileHash "$old\Clips\Demo.mp4").Hash -ne (Get-FileHash "$videos\Demo.mp4").Hash) {
    throw 'User data changed'
}
Write-Output 'Installation, migration, reinstall and uninstall passed.'
