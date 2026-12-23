# Builds the app without freezing the PC (games, Wallpaper Engine...).
# A normal build uses every CPU core for 2-3 minutes. This one runs at "Idle" priority
# (Windows gives the CPU to everything else first) and uses half the cores.
#   powershell -ExecutionPolicy Bypass -File tools\build-gentle.ps1
#   powershell -ExecutionPolicy Bypass -File tools\build-gentle.ps1 -Basic     # without HowLongToBeat and achievement files
param([switch]$Basic)

$root = Split-Path -Parent $PSScriptRoot
$cores = [Environment]::ProcessorCount
# On GitHub nobody is using the PC, so the build takes every core
$env:CARGO_BUILD_JOBS = if ($env:GITHUB_ACTIONS) { "$cores" } else { [string][math]::Max(2, [math]::Floor($cores / 2)) }
$script = if ($Basic) { "npx tauri build" } else { "npm run build:app" }
# No local folder names inside the built program
$env:RUSTFLAGS = "--remap-path-prefix=$root=. --remap-path-prefix=$env:USERPROFILE=/home"
$log = Join-Path $PSScriptRoot "build-gentle.log"

# MESH Ranks goes inside the installer, next to the app
& powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "sync-mesh-ranks.ps1")
if ($LASTEXITCODE -ne 0) { exit 1 }

# Child processes (cargo, rustc, node, makensis) inherit the Idle priority from cmd.
$p = Start-Process cmd.exe -ArgumentList "/c $script > `"$log`" 2>&1" -WorkingDirectory $root -WindowStyle Hidden -PassThru
if (-not $env:GITHUB_ACTIONS) { $p.PriorityClass = 'Idle' }
$p.WaitForExit()
Get-Content $log -Tail 4
exit $p.ExitCode
