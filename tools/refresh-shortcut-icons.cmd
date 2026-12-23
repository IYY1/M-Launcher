@echo off
rem Refreshes the launcher's shortcut icons (see refresh-shortcut-icons.ps1). Run through Explorer.
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0refresh-shortcut-icons.ps1"
