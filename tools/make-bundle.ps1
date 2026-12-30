# Build a portable copy of Broadside: broadside.exe (C runtime linked in, so a
# fresh Windows needs nothing installed), data\ships, a launcher .bat for the menu
# and one per demo and tutorial course, HOW TO PLAY.txt and STATUS.md; then zip it.
#
#   powershell -ExecutionPolicy Bypass -File tools\make-bundle.ps1 [-Out <folder>]
#
# Run from anywhere; Tachyon must be checked out beside this repo (..\Tachyon).
param([string]$Out = "")

$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
if ($Out -eq "") { $Out = Join-Path $repo "dist" }
$name = "Broadside-holiday"
$dir = Join-Path $Out $name

Push-Location $repo
try {
    $env:RUSTFLAGS = "-C target-feature=+crt-static"
    cargo build --release --target-dir target\bundle
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    $commit = (git rev-parse --short HEAD).Trim()
    $branch = (git rev-parse --abbrev-ref HEAD).Trim()
} finally {
    Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
    Pop-Location
}

if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
New-Item -ItemType Directory -Force (Join-Path $dir "data\ships") | Out-Null
Copy-Item (Join-Path $repo "target\bundle\release\broadside.exe") $dir
Copy-Item (Join-Path $repo "data\ships\*.yaml") (Join-Path $dir "data\ships")
Copy-Item (Join-Path $repo "bundle\HOW TO PLAY.txt") $dir
Copy-Item (Join-Path $repo "docs\STATUS.md") $dir

function Write-Launcher([string]$file, [string]$title, [string]$args_) {
    $bat = @"
@echo off
rem Broadside: $title. Opens maximised in Windows Terminal if it is there.
cd /d "%~dp0"
where wt >nul 2>nul
if %errorlevel%==0 (
  start "" wt --maximized --title "Broadside" -d "%~dp0." "%~dp0broadside.exe" $args_
) else (
  "%~dp0broadside.exe" $args_
)
"@
    Set-Content -Encoding ascii -Path (Join-Path $dir $file) -Value $bat
}

Write-Launcher "Broadside.bat" "the menu" ""
Write-Launcher "Demo 1 - Combat (frigate duel).bat" "combat demo" "--demo combat"
Write-Launcher "Demo 2 - Boarding.bat" "boarding demo" "--demo boarding"
Write-Launcher "Demo 3 - 74 against 74.bat" "ship of the line demo" "--demo line"
Write-Launcher "Demo 4 - The ship and her people.bat" "crew demo" "--demo crew"
Write-Launcher "Demo 5 - Commanding a squadron.bat" "squadron demo" "--demo squadron"
Write-Launcher "Demo 6 - The glass.bat" "glass demo" "--demo glass"
Write-Launcher "Demo 7 - Fog.bat" "fog demo" "--demo fog"
Write-Launcher "Demo 8 - A squall.bat" "squall demo" "--demo squall"
Write-Launcher "Demo 9 - Dinner at noon.bat" "dinner demo" "--demo dinner"
Write-Launcher "Demo 10 - Masts and sails (parallax).bat" "parallax demo" "--demo parallax"
Write-Launcher "Demo 11 - Going about (tack and wear).bat" "going-about demo" "--demo tack"
Write-Launcher "Demo 12 - A line goes about by signal.bat" "company demo" "--demo company"
Write-Launcher "Tutorial 1 - Commanding a squadron.bat" "squadron tutorial" "--tutorial squadron"
Write-Launcher "Tutorial 2 - Ship against ship.bat" "duel tutorial" "--tutorial duel"
Write-Launcher "Tutorial 3 - Stores and your people.bat" "supplies tutorial" "--tutorial supplies"

Set-Content -Encoding ascii -Path (Join-Path $dir "VERSION.txt") -Value "Broadside $branch $commit, built $(Get-Date -Format 'yyyy-MM-dd HH:mm') on $env:COMPUTERNAME"

$zip = Join-Path $Out "$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path $dir -DestinationPath $zip
Write-Output "Bundle: $dir"
Write-Output "Zip:    $zip ($([math]::Round((Get-Item $zip).Length / 1MB, 1)) MB)"
