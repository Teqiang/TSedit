<div align="center">

<img src="assets/tsedit_banner.jpg" alt="TSedit Banner" width="760" />

# TSedit v0.5 (BETA) — Advanced VPK File Explorer

**Native high-performance Source Engine archive explorer, 3D model studio, texture editor, and VGUI toolkit built with Rust, C++17, and WebGPU/WGSL.**

[![Platform](https://img.shields.io/badge/Platform-Windows%207%20%7C%2010%20%7C%2011%20%7C%20Linux%20(X11%2FWayland)-blue?style=for-the-badge)](#downloads)
[![Stack](https://img.shields.io/badge/Core-Rust%20%2B%20C%2B%2B17%20%2B%20WGSL-orange?style=for-the-badge)](#architecture)
[![GitHub Release](https://img.shields.io/github/v/release/Teqiang/TSedit?include_prereleases&style=for-the-badge&color=success)](https://github.com/Teqiang/TSedit/releases)
[![License](https://img.shields.io/badge/License-MIT-lightgrey?style=for-the-badge)](LICENSE)

[Downloads](https://github.com/Teqiang/TSedit/releases) • [What's New](#whats-new-in-tsedit-v05-beta) • [AddonInfo Format](#extended-addoninfotxt--addonvideogif-system) • [Discord](https://discord.com/invite/vTC7KCt3BD) • [Ko-fi](https://ko-fi.com/teqiang) • [PayPal](https://paypal.me/TeqiangTest)

</div>

---

## What's New in TSedit v0.5 (BETA)

**TSedit** is built as a next-generation, all-in-one modding successor to **[VPKEdit](https://github.com/craftablescience/VPKEdit)** (originally created by **craftablescience**). Using architectural foundations and format references from VPKEdit's source code alongside open-source Source Engine tooling, TSedit expands far beyond standard archive browsing into a unified native studio:

- **Built to Succeed VPKEdit in One Portable App:** Combines fast multi-tab VPK packing/editing with an integrated 3D model & animation studio, a non-destructive layered texture editor, a VGUI `.res` interface editor, BSP/DMX/PCF/PE/DLL inspectors, and native audio playback — all in a single executable with zero external runtime dependencies.
- **Hybrid C++17 + Rust + WGSL Engine:** Performance-critical codecs, image DSP filters, StudioMDL bone skinning/animation decompression, XPBD ragdoll physics, ICE encryption, and geometry cavity analysis run in native C++17 (`native/tsedit_cpp`), paired with Rust (`vpkedit-core` / `vpkedit-gui`) and WebGPU/WGSL shaders.
- **Blender-Workbench 3D Viewport:** Inspect models with *Original*, *Saturated (Lit & Unlit)*, *Wireframe*, *Clay/MatCap* presets (*Blender Clay*, *Red Sculpt Wax*, *Pearl Ceramic*, *Studio Metal*, *Blender 4-Light Rig*), *Cavity*, *Wireframe Overlay*, *X-Ray*, and *Silhouette Outline*.
- **Rich VPK Addon Showcase & Extended `addoninfo.txt`:** Supports animated `addonvideo.gif` banners, custom tab titles, clickable author profiles, multiple collaborator credits with links, and full `addonContent_*` tag detection.
- **VTF Configuration & Layered Texture Editor:** Dedicated **Configuration** and **Editor** panels featuring mipmap/flag inspection, multi-kernel normal-map generation, PNG/JPG/GIF-to-VTF conversion, brushes, system fonts, and non-destructive Photoshop-style layers/filters.

---

## Key Features

- **Native Speed & Cross-Platform Reach:** Single portable executable (`~20 MB`, zero `.NET` or Visual C++ Redistributable required) engineered for **Windows 7 (SP1), Windows 10, Windows 11 (x64)** and **Linux (X11 / Wayland)**.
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

---

## Credits & Acknowledgements

TSedit stands on the shoulders of the Source Engine modding community:
- **[VPKEdit](https://github.com/craftablescience/VPKEdit)** (*craftablescience*) — Core VPK architecture reference and inspiration for TSedit as a feature-expanded successor
- **Crowbar** (*ZeqMacaw*) & **SourceIO** (*REDxEYE*) — StudioMDL, VVD, VTX, and physics format references
- **VTFLib** (*Neil "Jed" Jedrzejewski & Ryan "Nemesis" Gregg*) & **VTFEdit Reloaded** (*Sky-rym, misyltoad, IAmKnotMax*) — VTF texture flags, formats, and normal map generation references
- **VIDE** (*Riintouge*) & **BSPSource** (*ata4*) — Source package and BSP references
- **Blender Workbench** (*Blender Foundation*) & **Valve Source SDK** — MatCap/Cavity shading and Studio/VGUI engine references
