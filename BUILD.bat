@echo off
setlocal
echo Building TSedit v0.6 (BETA) Release Binaries (Windows x64 & x32)...

set "VCVARS="
for %%P in (
  "%ProgramFiles%\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvarsall.bat"
  "%ProgramFiles%\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvarsall.bat"
  "%ProgramFiles%\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvarsall.bat"
  "%ProgramFiles(x86)%\Microsoft Visual Studio\2019\BuildTools\VC\Auxiliary\Build\vcvarsall.bat"
) do (
  if exist %%P set "VCVARS=%%~P"
)

echo.
echo [1/2] Building Windows 64-bit (x64)...
if defined VCVARS (
  cmd /c "call ""%VCVARS%"" amd64 >nul && cargo build --release --target x86_64-pc-windows-msvc -p vpkedit-core -p vpkedit-cli -p vpkedit-gui && cargo build --release --target x86_64-pc-windows-msvc -p tsedit-installer"
) else (
  cargo build --release --target x86_64-pc-windows-msvc -p vpkedit-core -p vpkedit-cli -p vpkedit-gui
  if errorlevel 1 exit /b 1
  cargo build --release --target x86_64-pc-windows-msvc -p tsedit-installer
)
if errorlevel 1 exit /b 1

echo.
echo [2/2] Building Windows 32-bit (x32)...
if defined VCVARS (
  cmd /c "call ""%VCVARS%"" x64_x86 >nul && cargo build --release --target i686-pc-windows-msvc -p vpkedit-core -p vpkedit-cli -p vpkedit-gui && cargo build --release --target i686-pc-windows-msvc -p tsedit-installer"
) else (
  cargo build --release --target i686-pc-windows-msvc -p vpkedit-core -p vpkedit-cli -p vpkedit-gui
  if errorlevel 1 exit /b 1
  cargo build --release --target i686-pc-windows-msvc -p tsedit-installer
)
if errorlevel 1 exit /b 1

echo.
echo Build complete:
echo   x64: target\x86_64-pc-windows-msvc\release\{tsedit.exe, tseditcli.exe, tsedit-installer.exe}
echo   x32: target\i686-pc-windows-msvc\release\{tsedit.exe, tseditcli.exe, tsedit-installer.exe}
endlocal
