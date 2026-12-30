# Third-Party Notices & Clean-Room Compliance

**TSedit** is licensed under the **MIT License** (see [LICENSE](LICENSE)).

All code inside `crates/` (Rust), `native/tsedit_cpp/` (C++17), and `assets/shaders/` (WGSL) was written cleanly in Rust, C++17, and WGSL using publicly documented binary file-format specifications. **Zero GPL-licensed source code, zero proprietary closed-source code, and zero Valve Source SDK source files are redistributed in this repository.**

---

## 1. Architectural Reference & Inspirations (MIT)

### VPKEdit (`craftablescience`)
TSedit uses architectural design references and VPK container concepts inspired by **VPKEdit** (`https://github.com/craftablescience/VPKEdit`), originally licensed under the **MIT License**:

```text
MIT License

Copyright (c) 2023-2025 craftablescience

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

---

## 2. Public Format Documentation & Community Tools

The following tools and documentation projects helped document Source Engine formats (VPK, VTF/VMT, MDL/VVD/VTX/PHY, BSP, PCF/DMX, WAV RIFF) — implemented cleanly in Rust/C++17 from binary format specifications:

- **VPKEdit** (`craftablescience`) — VPK, PAK, WAD3, PCK, GMA, ZIP format notes
- **VTFLib** (Neil "Jed" Jedrzejewski & Ryan "Nemesis" Gregg) & **VTFEdit Reloaded** (Sky-rym, misyltoad, IAmKnotMax) — VTF binary format & flags documentation
- **SourceIO** (`REDxEYE`, MIT) & **Crowbar** (`ZeqMacaw`) — MDL/VVD/VTX/PHY binary structure documentation
- **Source Particle Editor** (`nbc66`, MIT) — PCF/DMX particle binary structure & inspector UX inspiration
- **Soundcraft** (MIT) — Waveform / dBFS meter UX inspiration
- **Photocraft** & **Notepad++** — Layer editor & text validator UX inspiration

---

## 3. Permissive Rust Crates (`Cargo.toml` / `Cargo.lock`)

TSedit links only permissively licensed Rust dependencies (`MIT` / `Apache-2.0` / `BSD-3-Clause` / `ISC` / `Zlib`), including:
- `eframe` / `egui` (`MIT OR Apache-2.0`)
- `wgpu` (`MIT OR Apache-2.0`)
- `symphonia` (`MPL-2.0`, dynamically/cleanly used crate with zero copyleft contamination of independent source files)
- `rodio` (`MIT OR Apache-2.0`)
- `image`, `gif`, `glam`, `rayon`, `clap`, `rfd`, `rsa`, `sha2`, `md-5`, `crc32fast`, `zip`, `serde`, `serde_json`, `ttf-parser`, `cosmic-text`, `goblin`, `ureq`, `winreg` (`MIT OR Apache-2.0`)
