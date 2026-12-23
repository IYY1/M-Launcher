; مغلّف واحد مستقل (Single-EXE) يضم واجهة المثبّت العصري الداكن + WebView2Loader.dll + حزمة التثبيت.
; يفكهم بصمت في مجلد مؤقت تلقائي ($PLUGINSDIR)، يشغّل المثبّت العصري، وينظّف كل شي تلقائياً بعد الإغلاق.

Unicode true
Name "M Launcher Setup"
OutFile "..\M-Launcher-Setup.exe"
Icon "..\src-tauri\icons\icon.ico"
RequestExecutionLevel user
SilentInstall silent
SetCompressor /SOLID lzma

VIProductVersion "0.1.2.0"
VIAddVersionKey "ProductName" "M Launcher"
VIAddVersionKey "FileDescription" "M Launcher Modern Setup"
VIAddVersionKey "FileVersion" "0.1.2"
VIAddVersionKey "LegalCopyright" "M Launcher"

Section ""
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File "..\src-tauri\target\release\m-launcher-installer.exe"
  File "..\src-tauri\target\release\WebView2Loader.dll"
  File "/oname=payload-setup.exe" "..\src-tauri\target\release\bundle\nsis\M Launcher_0.1.2_x64-setup.exe"
  ExecWait '"$PLUGINSDIR\m-launcher-installer.exe"'
SectionEnd
