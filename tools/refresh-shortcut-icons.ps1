# Updates every M Launcher shortcut (Desktop, Start Menu, Windows Search, and Pinned Taskbar)
# Preserves the user's saved themed icon (theme-icon.json) if set, otherwise uses the default icon.
$installDir = "$env:LOCALAPPDATA\M Launcher"
$exe = Join-Path $installDir "m-launcher.exe"
$repoRoot = Split-Path -Parent $PSScriptRoot
$repoIco = Join-Path $repoRoot "src-tauri\icons\icon.ico"
$v3Ico = Join-Path $installDir "m-launcher-icon-v3.ico"
$log = Join-Path $PSScriptRoot "refresh-shortcut-icons.log"
$out = @()

if (-not (Test-Path $exe)) {
  "launcher not installed" | Out-File $log -Encoding utf8
  exit 1
}

# Keep base icon fresh in install dir
if (Test-Path $repoIco) {
  Copy-Item $repoIco $v3Ico -Force
  Remove-Item (Join-Path $installDir "m-launcher-icon-v2.ico") -Force -ErrorAction SilentlyContinue
  $out += "copied base icon: $v3Ico"
}

# Respect the user's saved theme icon so updates/reinstalls never revert their Desktop icon to default!
$iconTarget = $v3Ico
$themeFile = Join-Path $env:APPDATA "M-Launcher\theme-icon.json"
if (Test-Path $themeFile) {
  try {
    $savedKey = (Get-Content $themeFile -Raw | ConvertFrom-Json)
    if ($savedKey -and $savedKey -ne "default") {
      $themeIcoDir = Join-Path $env:APPDATA "M-Launcher\theme-icons"
      New-Item -ItemType Directory -Path $themeIcoDir -Force | Out-Null
      $themedDest = Join-Path $themeIcoDir "$savedKey-v2.ico"
      $repoThemed = Join-Path $repoRoot "src-tauri\icons\themes\$savedKey.ico"
      if (Test-Path $repoThemed) {
        Copy-Item $repoThemed $themedDest -Force
        Remove-Item (Join-Path $themeIcoDir "$savedKey.ico") -Force -ErrorAction SilentlyContinue
      }
      if (Test-Path $themedDest) {
        $iconTarget = $themedDest
        $out += "preserved themed icon: $themedDest"
      }
    }
  } catch {}
}

$sh = New-Object -ComObject WScript.Shell
$candidates = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)

foreach ($p in @(
  "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\M Launcher.lnk",
  "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\M Launcher\M Launcher.lnk",
  (Join-Path ([Environment]::GetFolderPath("Desktop")) "M Launcher.lnk")
)) {
  if (Test-Path $p -PathType Leaf) { [void]$candidates.Add($p) }
}

$scanDirs = @(
  "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar",
  "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\StartMenu",
  "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
)
foreach ($dir in $scanDirs) {
  if (Test-Path $dir) {
    Get-ChildItem -Path $dir -Filter "*.lnk" -Recurse -Depth 2 -ErrorAction SilentlyContinue | ForEach-Object {
      try {
        $lnk = $sh.CreateShortcut($_.FullName)
        if ($lnk.TargetPath -and ($lnk.TargetPath -ieq $exe -or $lnk.TargetPath -like "*\M Launcher\m-launcher.exe")) {
          [void]$candidates.Add($_.FullName)
        }
      } catch {}
    }
  }
}

foreach ($p in $candidates) {
  try {
    $l = $sh.CreateShortcut($p)
    $l.IconLocation = "$iconTarget,0"
    $l.Save()
    $out += "updated: $p"
  } catch {
    $out += "failed: $p ($($_.Exception.Message))"
  }
}

& ie4uinit.exe -ClearIconCache
& ie4uinit.exe -show

try {
  Add-Type -Namespace Win32 -Name ShellNotify -MemberDefinition @"
[System.Runtime.InteropServices.DllImport("shell32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)]
public static extern void SHChangeNotify(int wEventId, uint uFlags, string dwItem1, System.IntPtr dwItem2);
[System.Runtime.InteropServices.DllImport("shell32.dll")]
public static extern void SHChangeNotify(int wEventId, uint uFlags, System.IntPtr dwItem1, System.IntPtr dwItem2);
"@ -ErrorAction SilentlyContinue
  foreach ($p in $candidates) {
    [Win32.ShellNotify]::SHChangeNotify(0x00002000, 0x0005, $p, [IntPtr]::Zero)
  }
  [Win32.ShellNotify]::SHChangeNotify(0x08000000, 0x0000, [IntPtr]::Zero, [IntPtr]::Zero)
  $out += "shell notified"
} catch {}

$out += "icon cache rebuilt"
$out | Out-File $log -Encoding utf8
$out | ForEach-Object { Write-Host $_ }
