# TSedit v0.5 (BETA) — Advanced VPK File Explorer

Software nativo de alto rendimiento para **Windows (7 / 10 / 11)** y **Linux (X11 / Wayland)** escrito en Rust para explorar, analizar y editar paquetes VPK, mapas BSP, modelos 3D (MDL/VVD/VTX), texturas VTF/VMT, interfaces `.res` (VGUI/HUD), archivos binarios DMX/PCF/PE y audio del motor Source.

Creado por **Teqiang**
- Discord: https://discord.com/invite/vTC7KCt3BD
- Ko-fi: https://ko-fi.com/teqiang
- PayPal: https://paypal.me/TeqiangTest

## Compilación desde código fuente (Windows 7 / 10 / 11 x64)
Requisitos:
- Rust (toolchain MSVC `stable-x86_64-pc-windows-msvc`)
- Visual Studio Build Tools / C++ Desktop Workload (`vcvars64.bat`)

Ejecuta `BUILD.bat` o desde consola:
```bat
cargo build --release -p vpkedit-core -p vpkedit-cli -p vpkedit-gui
cargo build --release -p tsedit-installer
```

## Compilación desde código fuente (Linux x86_64 — X11 / Wayland)
Requisitos (Debian/Ubuntu):
- `build-essential`, `pkg-config`, `libasound2-dev`, `libx11-dev`, `libxkbcommon-dev`, `libwayland-dev`, `libgtk-3-dev` (para diálogos de archivos)

Ejecuta `./BUILD_LINUX.sh` o:
```bash
cargo build --release -p vpkedit-core -p vpkedit-cli -p vpkedit-gui
cargo build --release -p tsedit-installer
```

Los binarios finales se generan en `target/release/`.
