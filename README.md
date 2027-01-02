<div align="center">

<img src="assets/tsedit_banner.jpg" alt="TSedit Banner" width="760" />

# TSedit v0.7 — Advanced VPK File Explorer

**An advanced VPK file explorer and asset inspector built primarily in Rust to simplify modding for Source Engine games.**

[![Platform](https://img.shields.io/badge/Platform-Windows%207%20%7C%2010%20%7C%2011%20(x32%20%26%20x64)%20%7C%20Linux%20(X11%2FWayland)-blue?style=for-the-badge)](#downloads)
[![Stack](https://img.shields.io/badge/Core-Rust%20%2B%20C%2B%2B17%20%2B%20WGSL-orange?style=for-the-badge)](#architecture)
[![GitHub Release](https://img.shields.io/github/v/release/Teqiang/TSedit?include_prereleases&style=for-the-badge&color=success)](https://github.com/Teqiang/TSedit/releases)
[![License](https://img.shields.io/badge/License-MIT-lightgrey?style=for-the-badge)](LICENSE)

[Downloads](https://github.com/Teqiang/TSedit/releases) • [About & Warning](#about-tsedit) • [What's New](#whats-new-in-tsedit-v07) • [AddonInfo Format](#extended-addoninfotxt--addonvideogif-system) • [Discord](https://discord.com/invite/vTC7KCt3BD) • [Ko-fi](https://ko-fi.com/teqiang) • [PayPal](https://paypal.me/TeqiangTest)

</div>

---

## About TSedit

**TSedit** is an **Advanced VPK File Explorer** created with one main goal: making **Source Engine** modding faster, smoother, and more accessible.

### Why TSedit Was Created
This project started from **VPKEdit**, aiming to overcome persistent limitations found in the original workflow — such as crashes when opening VPK files, instability when saving archives, issues inspecting 3D models, lack of multi-format asset inspection, and general optimization bottlenecks. Rather than patching around those limits, TSedit evolved the concept into an advanced, forward-looking codebase written primarily in **Rust**.

### Design Philosophy & Companion Tools
TSedit does **not** aim to replace full production suites with overly complex editing pipelines. Its purpose is to be a powerful, deep, and comfortable **VPK viewer and explorer**, paired with **basic, quick-access editors** intended for small adjustments or emergency fixes inside an archive.

For full asset creation and heavy editing, dedicated external tools such as **Blender**, **Audacity**, **VLC**, etc. are still needed.

### Open Source (MIT License)
The project is released under the **MIT License** ([LICENSE](LICENSE)). You are free to use, study, modify, and redistribute the source code — as well as any icons, images, or files included in the project — chosen deliberately to keep usage and derivatives free from licensing restrictions.

> [!WARNING]
> **Beta Development Notice — Read Before Editing Archives**
> TSedit is currently in a **beta stage of development** and is actively updated to fix bugs and introduce improvements.
> It is primarily recommended as a **viewer and explorer**. Please exercise caution when using the built-in editors: they are designed for small tweaks and emergency edits only. The creator is **not responsible** for data loss, issues when saving VPKs, or corrupted VPK archives created with editing tools — always keep backups of important files.

---

## What's New in TSedit v0.7

- **Native Source MDL Decompiler:** Right-click any `.mdl` -> *Extract...* to either extract raw binaries directly or decompile all detected roots (`.qc`, reference & LOD `.smd`s, `_physics.smd`, `_anims/*.smd`, `.vta`, `.vrd`).
- **Advanced Image Studio & Properties:** Dedicated Rust viewer for `.png`, `.jpg`, `.gif`, `.raw`, `.dng`, `.tiff`, `.hdr`, `.exr`, `.svg`, `.webp`, `.qoi` with zoom loupe, live pixel probe, RGB histogram, dominant color palette, EXIF/PNG metadata inspection, frame playback, and preserved **Convert to VTF** workflow.
- **Perfected Rust VTF Engine (7.0–7.6):** Supports VTF 7.6 AXC (Deflate/Zstd), BC7/BC6H/BC4/BC5/ATI1N/ATI2N/float formats, Sinc/Bessel/Hanning/Hamming/Blackman/NICE filters, DuDv kernel, normal mip renormalization, Distance Field Alpha (SDF), and SphereMap 7th face.
- **Explorer Media Filters, `VideoPreview`, Neutral `pak01_000.vpk` & Merge VPK (`pak01_dir.vpk`):** Filter assets quickly inside the Explorer menu by format (`VIDEO`, `IMAGEN`, `AUDIO`, etc.), inspect/play videos, create instant 0 MB single-file `pak01_000.vpk` (v2) archives, merge multiple VPKs with size-priority + `_copy` tie handling, multi-select (`Ctrl+Click`) drag & extract to folder, configurable Rust archive extraction & checksum validation, and perceptual OKLab surfaces across **Windows & Linux**.

- **Native 32-bit (x32) & 64-bit (x64) PC Support:** Added full Windows 32-bit (`x32`) builds alongside 64-bit (`x64`) with `/LARGEADDRESSAWARE` (up to 4 GB virtual address space on 64-bit hosts / 3 GB on 32-bit Windows), 32-bit Steam/Source game auto-discovery (`Program Files\Steam`), 32-bit `wgpu` compatibility, and static Windows 7 MASM IAT shims (`assets/win7_compat_x86.asm`). Both **32-bit (x32)** and **64-bit (x64)** portable EXEs and installers run on **Windows 7 (SP1), Windows 10, and Windows 11** with zero external runtime DLLs.
- **Studio Charcoal UI Redesign & Custom Format Icons:** Matte dark studio theme (`#1D1F21` / `#26292C` / `#3A3E42` with crisp `#E0853A` accent highlights), custom Hammer++ icon for `.bsp` maps, custom particle icon for `.pcf` files, and clean image viewing without VTF prompts on `.png`/`.jpg`/`.gif` assets.
- **Interactive `.pcf` Particle Viewer & Editor:** Built-in Source Particle Editor studio featuring left-side effect hierarchy, real-time 3D sprite simulation (transport controls, speed, loop, circle/floor, control point manipulation), and a right-side inspector with Undo/Redo, Live Property Search, Initializers/Operators/Emitters/Renderers/Forces/Constraints/Children CRUD, and binary `.pcf` serialization.
- **Upgraded Audio Visualizer & Properties Inspector:** Per-channel Peak + RMS waveform with Source RIFF `cue` markers, live dBFS Peak/RMS/Hold meters, playback speed/loop controls, and a dedicated right-side Audio Properties panel (codec, WAV bit depth, sample rate, dynamics, crest factor, and `LIST/INFO`/`smpl` tags).
- **3D Studio Lighting, Shadows, Dark Room & Right-Side Materials:** Unified single-caster ground shadow with light-wash attenuation (no duplicate multi-light shadows), pitch-black **Dark Room** backdrop (`Cuarto Oscuro`) where only configured lights illuminate the model, refined eyeball gaze convergence/UV handling, and a right-side Materials panel with live `.vtf` texture thumbnails (or missing `?` glyph fallback).

**TSedit** is built as a next-generation, all-in-one modding successor to **[VPKEdit](https://github.com/craftablescience/VPKEdit)** (originally created by **craftablescience**). Using architectural foundations and format references from VPKEdit's source code alongside open-source Source Engine tooling, TSedit expands far beyond standard archive browsing into a unified native studio:

- **Built to Succeed VPKEdit in One Portable App:** Combines fast multi-tab VPK packing/editing with an integrated 3D model & animation studio, a non-destructive layered texture editor, a VGUI `.res` interface editor, BSP/DMX/PCF/PE/DLL inspectors, and native audio playback — all in a single executable with zero external runtime dependencies.
- **Hybrid C++17 + Rust + WGSL Engine:** Performance-critical codecs, image DSP filters, StudioMDL bone skinning/animation decompression, XPBD ragdoll physics, ICE encryption, and geometry cavity analysis run in native C++17 (`native/tsedit_cpp`), paired with Rust (`vpkedit-core` / `vpkedit-gui`) and WebGPU/WGSL shaders.
- **Blender-Workbench 3D Viewport:** Inspect models with *Original*, *Saturated (Lit & Unlit)*, *Wireframe*, *Clay/MatCap* presets (*Blender Clay*, *Red Sculpt Wax*, *Pearl Ceramic*, *Studio Metal*, *Blender 4-Light Rig*), *Cavity*, *Wireframe Overlay*, *X-Ray*, and *Silhouette Outline*.
- **Rich VPK Addon Showcase & Extended `addoninfo.txt`:** Supports animated `addonvideo.gif` banners, custom tab titles, clickable author profiles, multiple collaborator credits with links, and full `addonContent_*` tag detection.
- **VTF Configuration & Layered Texture Editor:** Dedicated **Configuration** and **Editor** panels featuring mipmap/flag inspection, multi-kernel normal-map generation, PNG/JPG/GIF-to-VTF conversion, brushes, system fonts, and non-destructive Photoshop-style layers/filters.

---

## Key Features

- **Native Speed & Cross-Platform Reach:** Single portable executable (`~20 MB`, zero `.NET` or Visual C++ Redistributable required) engineered for **Windows 7 (SP1), Windows 10, Windows 11 (32-bit x32 & 64-bit x64)** and **Linux (X11 / Wayland)**.
- **Advanced VPK Explorer:** Reorderable multi-tabs, instant search and format filtering (`3D`, `VTF`, `TEXT`, `RES`, `DLL`, etc.), multi-select drag-and-drop folder organization, full pack creation/editing, and Steam game Workshop shortcuts.
- **3D Studio & Source Character Tools (`MDL` / `VVD` / `VTX` / GoldSrc `v10`):**
  - Native Source animation playback with sequence filtering, pose parameters, events, bodygroup variants (`Skin` / presets), hitboxes, attachments, and `.phy` collision visualization.
  - Built-in **Faceposer** expressions, automatic eye blink & camera gaze controls, WAV dialogue lip-sync, multi-light SFM studio lighting, and XPBD *Shake Model 3D* ragdoll & jigglebone physics testing.
- **VGUI / `.res` UI Editor:** Interactive HUD preview across aspect ratios (`16:9`, `4:3`, etc.), element drag positioning/rotation, multi-language localization testing, and line-numbered synchronized `.res` source editing.
- **Integrated Asset Viewers:** `.bsp` map viewer, syntax-highlighted text/KV1/Squirrel editor, binary hex/DMX/PCF/PE/DLL inspector, VCrypt/ICE decryptor, and audio player.
- **Desktop Integration:** Configurable Discord Rich Presence (20+ UI languages including automatic System Language detection), Light Studio / Dark Console themes, and automatic GitHub release update checking.

---

## Extended `addoninfo.txt` & `addonvideo.gif` System

When opening a VPK, **TSedit** automatically scans for `addoninfo.txt`, `addonimage.*` (`.jpg`, `.jpeg`, `.png`, `.vtf`, `.tga`, `.bmp`, `.webp`), and animated **`addonvideo.gif`** banners (if `addonvideo.gif` is present, it is played in place of `addonimage`). It decodes UTF-8 and UTF-16 LE/BE (`BOM`) files and fully supports standard Valve KeyValues1 `//` comments.

### Supported Metadata Keys (Copy-Paste Template with Comments)

Creators can copy this updated `addoninfo.txt` template into their VPK mods so TSedit automatically displays clickable author links, collaborator credits, mod URLs, and content badges:

```text
"AddonInfo"
{
    // Target Steam AppID (550 = Left 4 Dead 2, 500 = L4D1, 4000 = Garry's Mod, 220 = HL2, 620 = Portal 2)
    addonSteamAppID         550

    // Custom mod title (TSedit also displays this on the open tab instead of raw workshop IDs)
    addontitle              "My Custom Addon"
    addonversion            "1.0"
    addonDescription        "Detailed description of your mod (supports multi-line text)."
    addontagline            "0"                     // Optional short tagline ("0" or "N/A" hides it)

    // Author & clickable profile links (TSedit turns the author name into a clickable link)
    addonauthor             "YourName"
    addonauthorurl          "https://steamcommunity.com/id/yourprofile" // Direct author URL (optional)
    addonauthorSteamID      "76561198000000000"     // SteamID64, custom ID, or Steam URL (used if addonauthorurl is omitted)
    addonSteamGroupName     "N/A"                   // Optional Steam group name

    // Clickable Mod / Workshop page link ("View VPK Page" button)
    addonURL0               "https://steamcommunity.com/sharedfiles/filedetails/?id=0000000000"

    // Extended Collaborators System (add as many addoncolabuserN / addoncolabuserNurl pairs as needed)
    addoncolabuser1         "@CollaboratorOne"
    addoncolabuser1url      "https://steamcommunity.com/id/collaborator1"
    addoncolabuser2         "@CollaboratorTwo"
    addoncolabuser2url      "https://steamcommunity.com/id/collaborator2"

    // Content Badges (set "1", "true", or "yes" to enable tag pills in TSedit)
    // Survivors
    addonContent_Survivors       "0"
    addonContent_Bill            "0"
    addonContent_Francis         "0"
    addonContent_Louis           "0"
    addonContent_Zoey            "0"
    addonContent_Coach           "0"
    addonContent_Ellis           "0"
    addonContent_Nick            "0"
    addonContent_Rochelle        "0"

    // Infected
    addonContent_CommonInfected  "0"
    addonContent_SpecialInfected "0"
    addonContent_BossInfected    "0"
    addonContent_Boomer          "0"
    addonContent_Charger         "0"
    addonContent_Hunter          "0"
    addonContent_Jockey          "0"
    addonContent_Smoker          "0"
    addonContent_Spitter         "0"
    addonContent_Tank            "0"
    addonContent_Witch           "0"

    // Asset & Mod Categories
    addonContent_Campaign        "0"
    addonContent_Map             "0"
    addonContent_Models          "0"
    addonContent_Skin            "0"
    addonContent_Weapon          "0"
    addonContent_WeaponModel     "0"
    addonContent_Items           "0"
    addonContent_Script          "0"
    addonContent_Sound           "0"
    addonContent_Music           "0"
    addonContent_Textures        "0"
    addonContent_UI              "0"
    addonContent_Prop            "0"
    addonContent_Prefab          "0"
    addonContent_Spray           "0"
    addonContent_BackgroundMovie "0"
    addonContent_Miscellaneous   "0"

    // Game Modes & Specific Weapons / Supplies
    addonContent_Coop            "0"
    addonContent_Mutations       "0"
    addonContent_Realism         "0"
    addonContent_RealismVersus   "0"
    addonContent_Scavenge        "0"
    addonContent_SinglePlayer    "0"
    addonContent_Survival        "0"
    addonContent_Versus          "0"
    addonContent_GrenadeLauncher "0"
    addonContent_M60             "0"
    addonContent_Melee           "0"
    addonContent_Pistol          "0"
    addonContent_Rifle           "0"
    addonContent_Shotgun         "0"
    addonContent_SMG             "0"
    addonContent_Sniper          "0"
    addonContent_Throwable       "0"
    addonContent_Adrenaline      "0"
    addonContent_Defibrillator   "0"
    addonContent_Medkit          "0"
    addonContent_Pills           "0"
    addonContent_Other           "0"
}
```

> **Tip:** Place an animated **`addonvideo.gif`** at the root of your VPK alongside `addoninfo.txt` (and optional fallback `addonimage.jpg`) to showcase a live animated preview inside TSedit.

---

## Architecture

| Component | Language | Purpose |
| --- | --- | --- |
| `native/tsedit_cpp` | **C++17** | Native engine modules: geometry cavity/normals (`tsedit_mesh`), DXT1/3/5 & ATI1N/2N codecs (`tsedit_vtf_codec`), VTF pixel formats & normal maps (`tsedit_vtf_pixel_formats`), Texture Editor RGBA DSP filters (`tsedit_image_dsp`), StudioMDL RLE/Quat48/Quat64/skinning/jigglebones (`tsedit_studio_anim`, `tsedit_studio_physics`), XPBD ragdoll solver (`tsedit_ragdoll_solver`), EyeRefract compositor, Faceposer visemes, Valve ICE/VICE cipher, MD5 & CRC32 (`tsedit_crypto_inspect`) |
| `crates/vpkedit-core` | **Rust** | VPK/BSP/MDL/VTF/DMX/PE containers, KV1/`addoninfo` parser, Steam discovery & safe FFI bridge (`cpp_bridge.rs`) |
| `crates/vpkedit-gui` | **Rust + WGSL** | GPU-accelerated `eframe`/`wgpu` studio UI, Workbench shaders (`assets/shaders/mdl.wgsl`), VTF/RES/3D editors & Discord RPC |
| `crates/vpkedit-cli` | **Rust** | Command-line VPK inspection & packing (`tseditcli`) |
| `crates/tsedit-installer` | **Rust** | Self-extracting Windows 7/10/11 (x32 & x64) & Linux portable setup (`TSedit-v0.7-Setup-Portable-x64.exe` / `TSedit-v0.7-Setup-Portable-x32.exe`) |

---

## Downloads

Grab the latest pre-built binaries directly from **[GitHub Releases](https://github.com/Teqiang/TSedit/releases)**:
- `TSedit-v0.7-Setup-Portable-x64.exe` — All-in-one installer / portable launcher for Windows 7 / 10 / 11 (64-bit x64).
- `TSedit-v0.7-Setup-Portable-x32.exe` — All-in-one installer / portable launcher for Windows 7 / 10 / 11 (32-bit x32).
- `TSedit-v0.7-Windows-x64-Portable.zip` — Standalone portable archive (64-bit x64).
- `TSedit-v0.7-Windows-x32-Portable.zip` — Standalone portable archive (32-bit x32).
- `tsedit-v0.7-linux-x64.tar.gz` — Native Linux x64 release (`tsedit`, `tseditcli`, `tsedit-installer`).

---

## Building from Source

### Windows (7 / 10 / 11 — 64-bit x64 & 32-bit x32)
**Requirements:**
- Rust (`stable-x86_64-pc-windows-msvc` and 32-bit MSVC target via `rustup target add i686-pc-windows-msvc`)
- Visual Studio / Build Tools with C++ Desktop Workload (`vcvarsall.bat` / MASM `ml.exe`)

Run `BUILD.bat` (builds both 64-bit x64 and 32-bit x32 automatically) or manually:
```bat
REM 64-bit (x64) inside vcvarsall.bat amd64:
cargo build --release --target x86_64-pc-windows-msvc -p vpkedit-core -p vpkedit-cli -p vpkedit-gui
cargo build --release --target x86_64-pc-windows-msvc -p tsedit-installer

REM 32-bit (x32) inside vcvarsall.bat x64_x86:
cargo build --release --target i686-pc-windows-msvc -p vpkedit-core -p vpkedit-cli -p vpkedit-gui
cargo build --release --target i686-pc-windows-msvc -p tsedit-installer
```

### Linux (64-bit & 32-bit — X11 / Wayland)
**Requirements (Debian/Ubuntu):**
```bash
sudo apt install build-essential g++ pkg-config libasound2-dev libx11-dev libxkbcommon-dev libwayland-dev libgtk-3-dev
```
Run `./BUILD_LINUX.sh` or:
```bash
cargo build --release -p vpkedit-core -p vpkedit-cli -p vpkedit-gui
```

Compiled binaries are output to `target/<target>/release/` (or `target/release/`).

---

## Licensing & References

TSedit is released under the **MIT License** ([LICENSE](LICENSE)). All Rust, C++17, and WGSL modules are clean-room implementations written from binary format specifications, with MIT third-party notices preserved in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Special thanks to the Source Engine modding community projects whose formats, tooling, and code were studied as **reference** for TSedit's specifications and workflows:
- **[VPKEdit](https://github.com/craftablescience/VPKEdit)** (*craftablescience*, MIT License) — Original VPK architecture reference and starting inspiration for TSedit
- **Crowbar**, **VTF / VTFLib**, **StudioMDL**, and **Hammer++** — Source MDL/QC/SMD decompilation, VTF texture flags, compilation, and BSP format references
- **Source Particle Editor** (*nbc66*, MIT), **Soundcraft** (MIT), **SourceIO** (*REDxEYE*, MIT), **Photocraft**, **VIDE**, and **BSPSource** (*ata4*) — Format specifications & workflow references
