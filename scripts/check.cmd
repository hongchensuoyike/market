@echo off
cd /d "%~dp0.."
cargo test --offline --lib
if errorlevel 1 exit /b 1
cargo check --all-targets --offline