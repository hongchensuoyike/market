@echo off
setlocal
cd /d "%~dp0"

rem If the app is already open, hand this launch to it instead of rebuilding under a locked exe.
tasklist /FI "IMAGENAME eq market.exe" 2>nul | find /I "market.exe" >nul
if not errorlevel 1 (
    start "" "%~dp0target\debug\market.exe"
    exit /b 0
)

echo Building Market...
cargo build --offline
if errorlevel 1 (
    echo.
    echo Build failed. Run "cargo build --offline" to see the full error.
    pause
    exit /b 1
)

start "" "%~dp0target\debug\market.exe"
exit /b 0