<div align="center">

<img src="assets/tsedit_banner.jpg" alt="TSedit Banner" width="760" />

# TSedit v0.5 (BETA) — Advanced VPK File Explorer

**Native high-performance Source Engine archive explorer, 3D model studio, texture editor, and VGUI toolkit built with Rust, C++17, and WebGPU/WGSL.**

[![Platform](https://img.shields.io/badge/Platform-Windows%207%20%7C%2010%20%7C%2011%20%7C%20Linux%20(X11%2FWayland)-blue?style=for-the-badge)](#downloads)
[![Stack](https://img.shields.io/badge/Core-Rust%20%2B%20C%2B%2B17%20%2B%20WGSL-orange?style=for-the-badge)](#architecture)
[![GitHub Release](https://img.shields.io/github/v/release/Teqiang/TSedit?include_prereleases&style=for-the-badge&color=success)](https://github.com/Teqiang/TSedit/releases)
[![License](https://img.shields.io/badge/License-MIT-lightgrey?style=for-the-badge)](LICENSE)

[Downloads](https://github.com/Teqiang/TSedit/releases) • [Discord](https://discord.com/invite/vTC7KCt3BD) • [Ko-fi](https://ko-fi.com/teqiang) • [PayPal](https://paypal.me/TeqiangTest)

</div>

---

## Key Features

- **Native Speed & Cross-Platform Reach:** Single portable executable (`~20 MB`, zero `.NET` or external runtime dependencies) engineered to run smoothly on **Windows 7 (SP1), Windows 10, Windows 11 (x64)** and **Linux (X11 / Wayland)**.
- **Advanced VPK Explorer:** Automatic parsing of `addoninfo.txt`, `addonimage.jpg`, and animated `addonvideo.gif` banners, multi-tab management with drag reordering, live filtering by format/name, batch drag-and-drop folder organization, and full pack creation/editing.
- **3D Studio & Blender-Workbench Renderer (MDL / VVD / VTX / GoldSrc v10):**
  - **Hybrid C++17 + WGSL Pipeline:** Native C++17 engine (`native/tsedit_cpp`) handles DXT/ATI & VTF pixel codecs, Sobel/multi-kernel normal maps, PhotoCraft image DSP, StudioMDL animation decompression/skinning/jigglebones, XPBD floor ragdoll physics, Faceposer viseme compilation, ICE decryption, MD5, and Laplace-Beltrami cavity curvature paired with custom WGSL shaders.
  - **Shading & Overlays:** Original, Saturated (Lit & Unlit), Wireframe, Sculpt MatCap presets (*Blender Clay*, *Red Sculpt Wax*, *Pearl Ceramic*, *Studio Metal*, *Blender 4-Light Rig*), **Cavity**, **Wireframe Overlay**, **X-Ray**, and **Silhouette Outline**.
  - **Source Animation & Character Tools:** Native Source Engine animation playback (with pose parameters, events & free-bone physics), Faceposer expressions, eye gaze/blink controls, WAV lip-sync, multi-light SFM studio mode, bodygroups/variants, hitboxes & `.phy` collision visualization.
- **VTF Configuration & Texture Editor:** Inspect mipmaps/flags/properties, convert images (`PNG`/`JPG`/`GIF`) to `.vtf`, and edit textures non-destructively with layers, brushes, eyedropper, system fonts, and filters.
- **VGUI / `.res` UI Editor:** Interactive HUD preview across resolutions (`16:9`, `4:3`, etc.), element positioning, multi-language localization testing, and synchronized `.res` source editor.
- **Integrated Asset Viewers:** `.bsp` map viewer, syntax-highlighted text/VDF editor, binary/DMX/PCF/PE/DLL inspector, and built-in audio player.
- **Desktop Integration:** Configurable Discord Rich Presence (20+ UI languages), Light Studio / Dark Console themes, and automatic GitHub release update checking.

---

## Architecture

| Component | Language | Purpose |
| --- | --- | --- |
| `native/tsedit_cpp` | **C++17** | Native engine modules: geometry cavity/normals, DXT1/3/5 & ATI1N/2N codecs, VTF pixel formats & mipmap resampling, PhotoCraft RGBA DSP filters, StudioMDL RLE/Quat48/Quat64/skinning/jigglebones, XPBD ragdoll solver, EyeRefract compositor, Faceposer visemes, Valve ICE/VICE cipher, MD5 & CRC32 |
| `crates/vpkedit-core` | **Rust** | VPK/BSP/MDL/VTF/DMX/PE containers, KV1/addoninfo, Steam discovery & safe FFI bridge (`cpp_bridge.rs`) |
| `crates/vpkedit-gui` | **Rust + WGSL** | GPU-accelerated `eframe`/`wgpu` studio UI, Workbench shaders (`assets/shaders/mdl.wgsl`), VTF/RES/3D editors & Discord RPC |
| `crates/vpkedit-cli` | **Rust** | Command-line VPK inspection & packing (`tseditcli`) |
| `crates/tsedit-installer` | **Rust** | Self-extracting Windows 7/10/11 portable setup (`TSedit-v0.5-BETA-Setup-Portable.exe`) |

---

## Downloads

Grab the latest pre-built binaries directly from **[GitHub Releases](https://github.com/Teqiang/TSedit/releases)**:
- `TSedit-v0.5-BETA-Setup-Portable.exe` — All-in-one installer / portable launcher for Windows 7 / 10 / 11 (x64).
- `TSedit-v0.5-BETA-Windows-x64-Portable.zip` — Standalone portable archive.

---

## Building from Source

### Windows (7 / 10 / 11 x64)
**Requirements:**
- Rust (`stable-x86_64-pc-windows-msvc`)
- Visual Studio / Build Tools with C++ Desktop Workload (`vcvars64.bat`)

Run `BUILD.bat` or in a Visual Studio x64 Native Tools prompt:
```bat
cargo build --release -p vpkedit-core -p vpkedit-cli -p vpkedit-gui
cargo build --release -p tsedit-installer
```

### Linux (x86_64 — X11 / Wayland)
**Requirements (Debian/Ubuntu):**
```bash
sudo apt install build-essential g++ pkg-config libasound2-dev libx11-dev libxkbcommon-dev libwayland-dev libgtk-3-dev
```
Run `./BUILD_LINUX.sh` or:
```bash
cargo build --release -p vpkedit-core -p vpkedit-cli -p vpkedit-gui
```

Compiled binaries are output to `target/release/`.

