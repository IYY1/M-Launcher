# يبني المثبّت العصري الداكن المستقل بالكامل (ملف واحد بدون أي DLL خارجية): M-Launcher-Setup.exe
# الاستخدام:
#   powershell -ExecutionPolicy Bypass -File tools\build-installer.ps1
#   powershell -ExecutionPolicy Bypass -File tools\build-installer.ps1 -SkipApp   (لو حزمة NSIS مبنية أصلاً)
param(
    [switch]$SkipApp
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

if (-not $SkipApp) {
    Write-Host "1/3 Building M Launcher NSIS payload gently..."
    & powershell -ExecutionPolicy Bypass -File "$PSScriptRoot\build-gentle.ps1"
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

$nsis = Join-Path $root "src-tauri\target\release\bundle\nsis\M Launcher_0.1.3_x64-setup.exe"
if (-not (Test-Path $nsis)) {
    Write-Error "NSIS payload not found at $nsis"
    exit 1
}

Copy-Item (Join-Path $root "src-tauri\icons\icon.png") (Join-Path $root "installer\ui\icon.png") -Force

$cores = if ($env:GITHUB_ACTIONS) { [Environment]::ProcessorCount } else { [Math]::Max(2, [int]([Environment]::ProcessorCount / 2)) }
$env:CARGO_BUILD_JOBS = "$cores"
$env:RUSTFLAGS = "--remap-path-prefix=$root=. --remap-path-prefix=$env:USERPROFILE=/home"
$env:CARGO_TARGET_DIR = Join-Path $root "src-tauri\target"

Write-Host "2/3 Building modern dark installer UI with $cores jobs at Idle priority..."
$proc = Start-Process -FilePath "cargo" `
    -ArgumentList "build", "--release", "--manifest-path", (Join-Path $root "installer\Cargo.toml") `
    -WorkingDirectory $root `
    -NoNewWindow -PassThru
$null = $proc.Handle
if (-not $env:GITHUB_ACTIONS) { $proc.PriorityClass = [System.Diagnostics.ProcessPriorityClass]::Idle }
$proc.WaitForExit()
if ($proc.ExitCode -ne 0) { exit $proc.ExitCode }

Write-Host "3/3 Packing standalone single-file M-Launcher-Setup.exe (with WebView2Loader.dll)..."
$makensis = (Get-Command makensis -ErrorAction SilentlyContinue).Source
if (-not $makensis) {
    $makensis = Join-Path $env:LOCALAPPDATA "tauri\NSIS\makensis.exe"
}
& $makensis /V2 (Join-Path $root "installer\bootstrap.nsi")
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$out = Join-Path $root "M-Launcher-Setup.exe"
$item = Get-Item $out
Write-Host ("Done! Built standalone: {0} ({1:N2} MB)" -f $item.FullName, ($item.Length / 1MB))
