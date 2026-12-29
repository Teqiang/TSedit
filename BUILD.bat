@echo off
setlocal
echo Building TSedit v0.5 (BETA) Release Binaries...
cargo build --release -p vpkedit-core -p vpkedit-cli -p vpkedit-gui
if errorlevel 1 exit /b 1
cargo build --release -p tsedit-installer
if errorlevel 1 exit /b 1
echo.
echo Build complete:
echo   target\release\tsedit.exe
echo   target\release\tseditcli.exe
echo   target\release\tsedit-installer.exe
endlocal
