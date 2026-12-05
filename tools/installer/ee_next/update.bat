@echo off
setlocal

REM === Empire Earth: The Art of Conquest - fetch + install ===
REM Needs only git; the rest uses Windows' built-in PowerShell.
REM Adjust the paths below if your layout differs.

set "PLAY=%~dp0"
if "%PLAY:~-1%"=="\" set "PLAY=%PLAY:~0,-1%"
set "REPO=%~dp0..\empire_earth_next"

REM Optional overrides (edit if needed):
set "REPO_URL=https://github.com/taislin/empire_earth_next"
set "REPO_BRANCH=rust"
set "RELEASES_REPO=Protryon/empire_earth_next"
set "EXE_REPO=taislin/empire_earth_next"

powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0update.ps1" ^
  -PlayDir "%PLAY%" -RepoPath "%REPO%" ^
  -RepoUrl "%REPO_URL%" -RepoBranch "%REPO_BRANCH%" -ReleasesRepo "%RELEASES_REPO%" -ExeRepo "%EXE_REPO%"

if errorlevel 1 (
  echo.
  echo FAILED. See the messages above.
  pause
  exit /b 1
)

echo.
pause
