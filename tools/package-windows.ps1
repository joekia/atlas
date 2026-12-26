# Builds ATLAS for Windows, on a Windows PC. The twin of tools/package-mac.sh. In PowerShell, in this repository's folder:
#   powershell -ExecutionPolicy Bypass -File tools\package-windows.ps1 -Install       and puts it in the Start menu, and opens it
#   powershell -ExecutionPolicy Bypass -File tools\package-windows.ps1 -Zip <file>    and packs it (GitHub's Windows does this)
#
# It needs Rust and Microsoft's C++ Build Tools. docs/WINDOWS.md says how they get there.
#
# The app is given the name of its Rust side (tools/native-id.ps1), as the Mac's is. With it, it takes the updates of its
# pages from GitHub by itself. When the Rust side has changed, it says so in Settings, and is built with this again.
# The sign-in, the queue, the downloads and the settings are kept outside the app, so a new one finds them.
#
# Written for the PowerShell that comes with Windows (5.1): plain letters only, and nothing newer.
param([switch]$Install, [string]$Zip)
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot

function Say($words) { Write-Host "package-windows: $words" }
function Stop-Here($words) { Say $words; exit 1 }

if ($Install -eq [bool]$Zip) { Stop-Here 'say -Install, or -Zip and a file' }
if ($env:OS -ne 'Windows_NT') { Stop-Here 'this needs Windows' }
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Stop-Here 'Rust is not on this PC. If it was just installed, close this window and open a new one'
}
$Finder = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$Tools = if (Test-Path $Finder) { & $Finder -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath }
if (-not $Tools) { Stop-Here "Microsoft's C++ Build Tools are not on this PC, or without `"Desktop development with C++`"" }
# Git for Windows turns the ends of lines into Windows' own unless it is told not to. The app has its pages built in as
# they are in the repository.
if ([IO.File]::ReadAllText((Join-Path $Root 'app/ui/index.html')).Contains("`r`n")) {
    Stop-Here 'the files have Windows'' ends of lines. Get the repository anew, with: git clone -c core.autocrlf=false'
}
# ATLAS would be open as an administrator too then, and the Start menu's could not reach it.
$Me = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if ($Install -and $Me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Stop-Here 'this PowerShell runs as administrator, and ATLAS does not need that. Open one from the Start menu, and run this there'
}
# Windows does not let go of a program that runs.
if ($Install -and (Get-Process -Name ATLAS, atlas-desktop -ErrorAction SilentlyContinue)) {
    Stop-Here 'ATLAS is open. Close it, then run this again'
}

$Version = (Get-Content -Raw (Join-Path $Root 'app/tauri.conf.json') | ConvertFrom-Json).version
Say "building version $Version. The first time takes a good while."
# The HTTPS library brings its assembler parts ready made, so that NASM is not needed too.
$env:AWS_LC_SYS_PREBUILT_NASM = '1'
$env:ATLAS_NATIVE = & (Join-Path $PSScriptRoot 'native-id.ps1')
Push-Location (Join-Path $Root 'app')
try { & cargo build --release --locked --features tauri/custom-protocol } finally { Pop-Location }
if ($LASTEXITCODE -ne 0) { Stop-Here 'the build failed. What cargo said stands above' }
$Built = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $Root 'app/target' }
$Program = Join-Path $Built 'release/atlas-desktop.exe'
if (-not (Test-Path $Program)) { Stop-Here "the built program is not at $Program" }

if ($Zip) {
    $Zip = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Zip)
    $Work = Join-Path ([IO.Path]::GetTempPath()) "atlas-$PID"
    New-Item -ItemType Directory -Force $Work, (Split-Path -Parent $Zip) | Out-Null
    try {
        Copy-Item $Program (Join-Path $Work 'ATLAS.exe')
        Compress-Archive -Force -Path (Join-Path $Work 'ATLAS.exe') -DestinationPath $Zip
    } finally { Remove-Item -Recurse -Force $Work }
    Say "packed: $Zip"
    exit 0
}

# For this user only, so Windows does not ask for an administrator.
$Place = Join-Path $env:LOCALAPPDATA 'Programs/ATLAS'
$App = Join-Path $Place 'ATLAS.exe'
$Before = Join-Path $Place 'ATLAS-before.exe'
New-Item -ItemType Directory -Force $Place | Out-Null
if (Test-Path $App) { Move-Item -Force $App $Before }
try { Copy-Item $Program $App } catch {
    if (Test-Path $Before) { Move-Item -Force $Before $App }
    Stop-Here "ATLAS could not be put in ${Place}: $($_.Exception.Message) What was there is back"
}
# A Windows app has no window to write to. What it says this first time goes to a file, to be read when something is wrong.
$Log = Join-Path $Place 'first-run.txt'
# It writes its own entry in the Start menu: only a program can put the name in it that Windows' media panel goes by.
$Entry = Start-Process -FilePath $App -ArgumentList '--start-menu' -Wait -PassThru -RedirectStandardError $Log
if ($Entry.ExitCode -eq 0) { Say "ATLAS $Version is in the Start menu." }
else { Say "ATLAS $Version is at $App. It could not be put in the Start menu: $([IO.File]::ReadAllText($Log).Trim())" }
Start-Process -FilePath $App -WorkingDirectory $Place -RedirectStandardError $Log
Say "It opens now. What it writes down until it is closed is in $Log"
