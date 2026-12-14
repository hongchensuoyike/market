@echo off
rem Windows entry point for the Market desktop release build.
rem cargo builds, then the exe is copied to dist\market.exe; see build-windows.ps1.
rem The content stays ASCII-only so cmd decodes it the same on every system locale.
setlocal
set "PS1=%~dp0build-windows.ps1"
if not exist "%PS1%" (
    echo build-windows.ps1 is missing next to %~f0
    pause
    exit /b 1
)
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%PS1%" %*
set code=%errorlevel%
if not "%code%"=="0" (
    echo.
    echo Windows build failed with code %code%.
    pause
)
exit /b %code%
