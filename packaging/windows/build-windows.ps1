# Build the Windows installer + portable zip (Spec 15). Run on Windows:
#   pwsh packaging\windows\build-windows.ps1
# Requires: Rust nightly toolchain (repo pin), NSIS on PATH (makensis).
$ErrorActionPreference = "Stop"
$Root = Resolve-Path "$PSScriptRoot\..\.."
Set-Location $Root
cargo build --release
$Stage = "$Root\dist\windows"
New-Item -ItemType Directory -Force $Stage | Out-Null
Copy-Item "target\release\cohere-transcribe-desktop.exe" $Stage
Copy-Item "assets\fonts\OFL-ReadexPro.txt", "assets\fonts\OFL-IBMPlexSansArabic.txt" $Stage
# Portable zip (no install): binary + licenses. ffmpeg must be on PATH.
Compress-Archive -Path "$Stage\*" -DestinationPath "$Root\dist\cohere-transcribe-desktop-windows.zip" -Force
if (Get-Command makensis -ErrorAction SilentlyContinue) {
    & makensis "packaging\windows\cohere-transcribe.nsi"
    Write-Host "dist\cohere-transcribe-desktop-setup.exe"
} else {
    Write-Warning "makensis (NSIS) not on PATH — installer skipped; zip still written. Install NSIS: https://nsis.sourceforge.io/Download"
}
Write-Host "dist\cohere-transcribe-desktop-windows.zip"
