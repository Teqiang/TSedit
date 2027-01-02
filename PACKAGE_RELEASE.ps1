param(
    [string]$Version = "v0.7",
    [string]$TargetDir = "target\release"
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $Root

$OutRoot = Join-Path $Root "dist\TSedit-$Version-GitHub-Release"
$PortableDir = Join-Path $OutRoot "TSedit-$Version-Windows-x64-Portable"

if (Test-Path $OutRoot) { Remove-Item -Recurse -Force $OutRoot }
New-Item -ItemType Directory -Force -Path $PortableDir | Out-Null

$GuiExe = Join-Path $TargetDir "tsedit.exe"
$CliExe = Join-Path $TargetDir "tseditcli.exe"
$SetupExe = Join-Path $TargetDir "tsedit-installer.exe"

foreach ($f in @($GuiExe, $CliExe, $SetupExe)) {
    if (-not (Test-Path $f)) {
        throw "Missing compiled binary: $f. Build release binaries before packaging."
    }
}

Copy-Item $GuiExe (Join-Path $PortableDir "tsedit.exe") -Force
Copy-Item $CliExe (Join-Path $PortableDir "tseditcli.exe") -Force
Copy-Item "LICENSE" (Join-Path $PortableDir "LICENSE") -Force
Copy-Item "THIRD_PARTY_NOTICES.md" (Join-Path $PortableDir "THIRD_PARTY_NOTICES.md") -Force
Copy-Item "README.md" (Join-Path $PortableDir "README.md") -Force

$ZipPath = Join-Path $OutRoot "TSedit-$Version-Windows-x64-Portable.zip"
[System.IO.Compression.ZipFile]::CreateFromDirectory($PortableDir, $ZipPath, [System.IO.Compression.CompressionLevel]::Optimal, $false)

$SetupOut = Join-Path $OutRoot "TSedit-$Version-Setup-Portable-x64.exe"
Copy-Item $SetupExe $SetupOut -Force

# Clean source zip straight from root (skips target/, dist/, .git/ without OneDrive staging locks)
$SourceZip = Join-Path $OutRoot "TSedit-$Version-Source-WebReady.zip"
$zip = [System.IO.Compression.ZipFile]::Open($SourceZip, [System.IO.Compression.ZipArchiveMode]::Create)
try {
    $rootPrefixLen = $Root.TrimEnd('\','/').Length + 1
    Get-ChildItem -Force -Recurse $Root -File | Where-Object {
        $rel = $_.FullName.Substring($rootPrefixLen)
        -not ($rel -match '^(target|dist|\.git)(\\|/)')
    } | ForEach-Object {
        $rel = $_.FullName.Substring($rootPrefixLen).Replace('\', '/')
        $entry = $zip.CreateEntry($rel, [System.IO.Compression.CompressionLevel]::Optimal)
        $es = $entry.Open()
        try {
            $fs = [System.IO.File]::Open($_.FullName, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::ReadWrite)
            try { $fs.CopyTo($es) } finally { $fs.Dispose() }
        } finally {
            $es.Dispose()
        }
    }
} finally {
    $zip.Dispose()
}

$NotesPath = Join-Path $OutRoot "RELEASE_NOTES_$Version.md"
$NotesTemplate = @'
# TSedit __VER__

Major update for **TSedit** — an advanced VPK file explorer and native Source Engine modding studio written in Rust, C++17, and WebGPU/WGSL for **Windows 7 / 10 / 11 (x64 & x32)** and **Linux (X11 / Wayland)**.

### What's New in TSedit __VER__:
- **Native Source `.mdl` Decompiler:** Right-click any `.mdl` file and choose *Extract...* to extract compiled binaries directly or decompile detected roots (`.qc`, reference & LOD `.smd` meshes, `_physics.smd`, `_anims/*.smd`, `.vta`, and `.vrd`) directly from the archive. `.mdl` files feature a custom tool icon in Explorer.
- **Image Studio & Properties Panel:** Dedicated Rust viewer for `.png`, `.jpg`, `.jpeg`, `.gif`, `.raw`, `.dng`, `.tiff`, `.hdr`, `.exr`, `.svg`, `.webp`, and `.qoi` assets with smooth cursor-centered zoom, live pixel probe, RGB histogram, dominant color palette, EXIF/chunk metadata inspection, frame playback controls, and integrated **Convert to VTF** workflow.
- **Upgraded Rust VTF Engine (7.0–7.6):** Full support for VTF 7.6 auxiliary compression (Zstd / Deflate), `BC7`, `BC6H`, `BC4`/`ATI1N`, `BC5`/`ATI2N`, float/HDR pixel formats, `Sinc` / `Bessel` / `Hanning` / `Hamming` / `Blackman` / `NICE` mipmap filters, `DuDv` normal maps, normal mip renormalization, Distance Field Alpha (`SDF`), and 7th-face SphereMap generation.
- **Explorer Upgrades & Video Preview:** Built-in `VideoPreview` player/inspector, multi-select format filter popover (`VIDEO`, `IMAGE`, `AUDIO`, `VTF`, `3D`, `BSP`, etc.), file sizes displayed on all files inside folders, left Explorer context menu (*Create Folder...*, *Add Folder...*, *Add File...*), root `.vpk` *Delete* action with warning confirmation, and `Ctrl + Left Click` / `Shift + Click` multi-selection with drag-and-drop move and multi-extract to folder.
- **Instant Neutral `pak01_000.vpk` & Merge VPK (`pak01_dir.vpk`):** Clicking *Create VPK File* opens an instant 0 B single-file `pak01_000.vpk` (v2) ready to edit, alongside a new *Merge VPK Files* card that combines multiple VPKs into `pak01_dir.vpk` with size-priority collision handling and `_copy` suffixing for equal-size ties.
- **Pure-Rust Archive Extraction & Integrity Options:** Unified extraction engine (`overwrite existing`, `preserve folder hierarchy`, `CRC32 validation`, `VPK v2 MD5 table`, and path-traversal sanitization), plus full **Linux** + **Windows** CI workflow support and perceptual OKLab surfaces.
- **Localization & Cleanup:** Translated *Advanced VPK File Explorer* welcome subtitle across 20 languages, removed user tracking/monitor telemetry while preserving Discord Rich Presence controls, and trimmed unused repository assets (~17 MB saved).

### Downloads:
- `TSedit-__VER__-Setup-Portable-x64.exe` — Windows x64 Setup & Portable Extractor
- `TSedit-__VER__-Windows-x64-Portable.zip` — Windows x64 Portable Archive (`tsedit.exe` + `tseditcli.exe`)
- `TSedit-__VER__-Source-WebReady.zip` — Complete Clean Source Package
- `SHA256SUMS.txt` — SHA-256 Checksums
'@
$NotesTemplate.Replace("__VER__", $Version) | Set-Content -Path $NotesPath -Encoding UTF8

$HashFile = Join-Path $OutRoot "SHA256SUMS.txt"
Get-FileHash $ZipPath, $SetupOut, $SourceZip -Algorithm SHA256 |
    ForEach-Object { "$($_.Hash.ToLowerInvariant())  $(Split-Path -Leaf $_.Path)" } |
    Set-Content -Path $HashFile -Encoding UTF8

Write-Host "Release package ready in: $OutRoot"
Get-ChildItem $OutRoot -File | Select-Object Name, Length | Format-Table -AutoSize
