<div align="center">

<img src="assets/tsedit_banner.jpg" alt="TSedit Banner" width="760" />

# TSedit v0.7 — Advanced VPK File Explorer

**An advanced VPK file explorer and asset inspector built primarily in Rust to simplify modding for Source Engine games.**

[![Platform](https://img.shields.io/badge/Platform-Windows%207%20%7C%2010%20%7C%2011%20(x32%20%26%20x64)%20%7C%20Linux%20(X11%2FWayland)-blue?style=for-the-badge)](#downloads)
[![Stack](https://img.shields.io/badge/Core-Rust%20%2B%20C%2B%2B17%20%2B%20WGSL-orange?style=for-the-badge)](#architecture)
[![GitHub Release](https://img.shields.io/github/v/release/Teqiang/TSedit?include_prereleases&style=for-the-badge&color=success)](https://github.com/Teqiang/TSedit/releases)
[![License](https://img.shields.io/badge/License-MIT-lightgrey?style=for-the-badge)](LICENSE)

[Downloads](https://github.com/Teqiang/TSedit/releases) • [About](#about-tsedit) • [Features](#features) • [AddonInfo Format](#extended-addoninfotxt--addonvideogif-system) • [Discord](https://discord.com/invite/vTC7KCt3BD) • [Ko-fi](https://ko-fi.com/teqiang) • [PayPal](https://paypal.me/TeqiangTest)

</div>

---

## About TSedit

**TSedit** is an **Advanced VPK File Explorer** built to make modding **Source Engine** games easier.

The idea started from **[VPKEdit](https://github.com/craftablescience/VPKEdit)**, which still has issues when inspecting 3D models, crashes when opening VPK files, performance bottlenecks, and no multi-file inspection system. Because of that, TSedit took that base forward and rebuilt it into a more advanced codebase written primarily in **Rust**.

TSedit is not meant to replace complex production software — its goal is to be an advanced, thorough VPK viewer and explorer with a comfortable interface and basic editors for small adjustments or quick emergency changes. Dedicated tools like **Blender**, **Audacity**, **VLC**, etc. are still needed for full content creation.

The project is licensed under the **MIT License** ([LICENSE](LICENSE)): you can freely use the code as well as any image, icon, or file inside the program, chosen specifically to avoid licensing problems. TSedit is updated regularly to fix bugs and add improvements.

> [!WARNING]
> **Beta Notice**
> TSedit is still in beta. It is recommended primarily for viewing and inspecting files. Please be careful when using the **quick-editing tools**, as they are still being tested and are meant for small edits or emergency fixes.

---

## Features

- **Advanced VPK Explorer:** Reorderable multi-tabs, instant search, multi-select format filtering (`VIDEO`, `IMAGE`, `AUDIO`, `VTF`, `3D`, `BSP`, `TEXT`, `RES`, `DLL`, etc.), file sizes on folders and internal files, `Ctrl + Left Click` / `Shift + Click` multi-selection with drag-and-drop move and multi-extract, instant 0 B neutral `pak01_000.vpk` (v2) creation, multi-VPK merging into `pak01_dir.vpk` (size priority + `_copy` tie suffix), left-pane folder creation (`Create Folder...`, `Add Folder...`, `Add File...`) and `.vpk` delete confirmation, configurable Rust archive extraction (`overwrite`, `preserve hierarchy`, `CRC32 validation`, `VPK v2 MD5 table`), and Steam game Workshop shortcuts.
- **Source `.mdl` Decompiler:** Right-click any `.mdl` -> *Extract...* to extract compiled binaries directly or decompile detected roots (`.qc`, reference & LOD `.smd`s, `_physics.smd`, `_anims/*.smd`, `.vta`, `.vrd`).
- **3D Studio & Character Tools (`MDL` / `VVD` / `VTX` / GoldSrc `v10`):**
  - Blender-Workbench 3D viewport (*Original*, *Saturated (Lit & Unlit)*, *Wireframe*, *Clay/MatCap* presets, *Cavity*, *Wireframe Overlay*, *X-Ray*, *Silhouette Outline*), unified ground shadow, **Dark Room** mode, and right-side Materials panel with `.vtf` thumbnails.
  - Native Source animation playback with sequence filtering, pose parameters, events, bodygroup variants (`Skin` / presets), hitboxes, attachments, and `.phy` collision visualization.
  - Built-in **Faceposer** expressions, eye blink & camera gaze controls, WAV dialogue lip-sync, multi-light studio lighting, and XPBD *Shake Model 3D* ragdoll & jigglebone physics testing.
- **Rust VTF Engine (7.0–7.6) & Texture Editor:** Supports VTF 7.6 AXC (Deflate/Zstd), `BC7`, `BC6H`, `BC4`/`ATI1N`, `BC5`/`ATI2N`, float/HDR pixel formats, `Sinc` / `Bessel` / `Hanning` / `Hamming` / `Blackman` / `NICE` mip filters, normal-map generation + `DuDv` kernel, normal mip renormalization, Distance Field Alpha (`SDF`), SphereMap 7th face, plus layered editing (brushes, system fonts, filters, PNG/JPG/GIF-to-VTF conversion).
- **Image Studio & Properties:** Dedicated Rust viewer for `.png`, `.jpg`, `.jpeg`, `.gif`, `.raw`, `.dng`, `.tiff`, `.hdr`, `.exr`, `.svg`, `.webp`, and `.qoi` assets with smooth cursor-centered zoom, live pixel probe, RGB histogram, dominant color palette, EXIF/chunk inspection, frame playback, and **Convert to VTF**.
- **Interactive `.pcf` Particle Viewer & Editor:** Left-side effect hierarchy, real-time 3D sprite simulation (transport controls, speed, loop, circle/floor, control points), and inspector with Undo/Redo, property search, Initializers/Operators/Emitters/Renderers/Forces/Constraints/Children CRUD, and binary `.pcf` saving.
- **Audio & Video Inspectors:** Per-channel Peak + RMS waveform with RIFF `cue` markers, live dBFS meters, playback speed/loop controls, Audio Properties panel (`codec`, bit depth, sample rate, crest factor, `LIST/INFO`/`smpl` tags), plus built-in `VideoPreview` inspector/player.
- **VGUI / `.res` UI Editor & Asset Inspectors:** Interactive HUD preview across aspect ratios (`16:9`, `4:3`, etc.), element drag positioning/rotation, multi-language preview, `.bsp` map viewer, syntax-highlighted text/KV1/Squirrel editor, binary hex/DMX/PE/DLL inspector, and VCrypt/ICE decryptor.
- **Rich VPK Addon Showcase:** Supports animated `addonvideo.gif` banners, custom tab titles, clickable author profiles, collaborator credits, and `addonContent_*` tags.
- **Cross-Platform & Desktop Integration:** Single portable executable engineered for **Windows 7 (SP1), Windows 10, Windows 11 (x32 & x64)** and **Linux (X11 / Wayland)** (`~20 MB`, zero external runtime dependencies), Light Studio / Dark Console perceptual OKLab themes, 20+ UI languages, Discord Rich Presence, and automatic GitHub release update checking.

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
