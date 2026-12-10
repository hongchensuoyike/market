#!/usr/bin/env pwsh
# help: start
#   build-windows.cmd                 release build, copy the exe to dist\market.exe
#   build-windows.cmd -Debug          debug build (target\debug)
#   build-windows.cmd -Run            launch the built exe when the build finishes
#   build-windows.cmd -Online         let cargo reach the registry (default is --offline)
#   build-windows.cmd -OutDir PATH    copy the exe elsewhere (default: dist)
# help: end
#
# Builds the Windows desktop app. The coin logos and the window icon are embedded at build
# time, so the exe has no side files: copy dist\market.exe anywhere and run it. Preferences
# and the quote cache stay in %APPDATA%\market\data. A running market.exe is closed first,
# because the linker cannot replace a locked file.
Set-StrictMode -Version Latest
# Native tools report failure through their exit code, not a PowerShell exception. cargo writes
# progress to stderr, and PowerShell 5.1 turns redirected stderr into error records, so keep
# going and check $LASTEXITCODE instead of stopping on every line.
$ErrorActionPreference = 'Continue'

$repoRoot = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $repoRoot

function Say([string]$Text) { Write-Host $Text -ForegroundColor Cyan }
function Step([string]$Text) { Write-Host ''; Write-Host "==> $Text" -ForegroundColor Cyan }
function Note([string]$Text) { Write-Host $Text -ForegroundColor DarkGray }
function Die([string]$Text) { Write-Host "error: $Text" -ForegroundColor Red; exit 1 }

function Show-Help {
    $inside = $false
    foreach ($line in Get-Content -LiteralPath $PSCommandPath) {
        if ($line -match '^# help: start$') { $inside = $true; continue }
        if ($line -match '^# help: end$') { break }
        if ($inside) { Write-Host ($line -replace '^# ?', '') }
    }
}

$debugBuild = $false
$online = $false
$runAfter = $false
$outDir = 'dist'

for ($i = 0; $i -lt $args.Count; $i++) {
    switch -Regex ([string]$args[$i]) {
        '^(-h|--help|-help)$' { Show-Help; exit 0 }
        '^(-d|--debug|-Debug)$' { $debugBuild = $true; break }
        '^(-r|--run|-Run)$' { $runAfter = $true; break }
        '^(-online|--online|-Online)$' { $online = $true; break }
        '^(-outdir|--outdir|-OutDir)$' {
            $i++
            if ($i -ge $args.Count) { Die '-OutDir needs a directory' }
            $outDir = [string]$args[$i]
            break
        }
        default { Die "unknown option: $($args[$i]) (try --help)" }
    }
}

$profileDir = if ($debugBuild) { 'debug' } else { 'release' }
$profileName = if ($debugBuild) { 'dev' } else { 'release' }

# Cargo refuses to replace target\<profile>\market.exe while the app is open.
$running = @(Get-Process -Name 'market' -ErrorAction SilentlyContinue)
if ($running.Count -gt 0) {
    Step 'Closing the running Market'
    $running | Stop-Process -Force
    $deadline = (Get-Date).AddSeconds(5)
    while (@(Get-Process -Name 'market' -ErrorAction SilentlyContinue).Count -gt 0) {
        if ((Get-Date) -gt $deadline) { Die 'could not close market.exe; close it by hand and retry' }
        Start-Sleep -Milliseconds 100
    }
    Note 'market.exe was running and has been closed.'
}

$version = '0.0.0'
foreach ($line in Get-Content -LiteralPath (Join-Path $repoRoot 'Cargo.toml')) {
    if ($line -match '^\s*version\s*=\s*"([^"]+)"') { $version = $Matches[1]; break }
}

$cargoArgs = @('build')
if (-not $debugBuild) { $cargoArgs += '--release' }
if (-not $online) { $cargoArgs += '--offline' }

Step "Building Market $version for Windows ($profileName)"
Say "  cargo $($cargoArgs -join ' ')"
& cargo @cargoArgs
if ($LASTEXITCODE -ne 0) { Die "cargo build failed with exit code $LASTEXITCODE" }

$built = Join-Path $repoRoot "target\$profileDir\market.exe"
if (-not (Test-Path -LiteralPath $built)) { Die "cargo reported success but $built is missing" }

if (-not [System.IO.Path]::IsPathRooted($outDir)) { $outDir = Join-Path $repoRoot $outDir }
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
$dest = Join-Path $outDir 'market.exe'
Copy-Item -LiteralPath $built -Destination $dest -Force

$sizeMb = [math]::Round((Get-Item -LiteralPath $dest).Length / 1MB, 1)
Step 'Done'
Say "  $dest  ($sizeMb MB)"
Note 'One file: copy it anywhere. Preferences live in %APPDATA%\market\data.'

if ($runAfter) {
    Step 'Launching'
    Start-Process -FilePath $dest
}
exit 0
