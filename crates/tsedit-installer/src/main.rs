#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("TSedit Installer supports Windows (7/10/11) and Linux.");

use eframe::egui::{self, Color32, ColorImage, CornerRadius, Margin, Stroke, TextureHandle, TextureOptions};
use flate2::read::GzDecoder;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

static BANNER_BYTES: &[u8] = include_bytes!("../../../assets/tsedit_banner.jpg");
static LOGO_ICO_BYTES: &[u8] = include_bytes!("../../../assets/logo.ico");
static LOGO_PNG_BYTES: &[u8] = include_bytes!("../../../assets/logo.png");
static LICENSE_BYTES: &[u8] = include_bytes!("../../../LICENSE");
static NOTICES_BYTES: &[u8] = include_bytes!("../../../THIRD_PARTY_NOTICES.md");
static README_BYTES: &[u8] = include_bytes!("../../../README.md");
static TSEDIT_EXE_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/tsedit.exe.gz"));
static TSEDITCLI_EXE_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/tseditcli.exe.gz"));

fn install_clean_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "noto_mono".to_owned(),
        egui::FontData::from_static(include_bytes!("../../../assets/fonts/NotoSansMono-Regular.ttf")).into(),
    );
    #[cfg(windows)]
    let sys_fonts: &[(&str, &str)] = &[
        ("win_segoe", r"C:\Windows\Fonts\segoeui.ttf"),
        ("win_arial", r"C:\Windows\Fonts\arial.ttf"),
        ("win_tahoma", r"C:\Windows\Fonts\tahoma.ttf"),
    ];
    #[cfg(target_os = "linux")]
    let sys_fonts: &[(&str, &str)] = &[
        ("lnx_noto", "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"),
        ("lnx_dejavu", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        ("lnx_liberation", "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"),
    ];
    #[cfg(not(any(windows, target_os = "linux")))]
    let sys_fonts: &[(&str, &str)] = &[];

    let mut idx = 0usize;
    for &(id, path) in sys_fonts {
        if let Ok(bytes) = fs::read(path) {
            fonts.font_data.insert(id.to_owned(), egui::FontData::from_owned(bytes).into());
            if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                prop.insert(idx.min(prop.len()), id.to_owned());
                idx += 1;
            }
        }
    }
    if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        mono.insert(0, "noto_mono".to_owned());
    }
    if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        prop.push("noto_mono".to_owned());
    }
    ctx.set_fonts(fonts);
}

fn load_app_icon() -> Option<Arc<egui::IconData>> {
    let img = image::load_from_memory(LOGO_PNG_BYTES).ok()?;
    let rgba = img.to_rgba8();
    Some(Arc::new(egui::IconData {
        rgba: rgba.as_raw().clone(),
        width: rgba.width(),
        height: rgba.height(),
    }))
}

fn default_install_dir() -> PathBuf {
    #[cfg(windows)]
    {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from(r"C:\TSedit"))
            .join("Programs")
            .join("TSedit")
    }
    #[cfg(not(windows))]
    {
        dirs::data_local_dir()
            .unwrap_or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("/opt"))
                    .join(".local/share")
            })
            .join("TSedit")
    }
}

fn default_portable_dir() -> PathBuf {
    #[cfg(windows)]
    {
        dirs::data_local_dir()
            .unwrap_or_else(|| std::env::temp_dir())
            .join("TSedit-Portable")
    }
    #[cfg(not(windows))]
    {
        std::env::temp_dir().join("TSedit-Portable")
    }
}

fn write_monitor_consent_preference(allow_share: bool) {
    let Some(cfg_dir) = dirs::config_dir() else {
        return;
    };
    let app_dir = cfg_dir.join("teqiang");
    let _ = fs::create_dir_all(&app_dir);
    let path = app_dir.join("tsedit.json");

    let mut root = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .filter(|v| v.is_object())
        .unwrap_or_else(|| serde_json::json!({}));

    if let Some(obj) = root.as_object_mut() {
        obj.insert(
            "monitor_consent".to_string(),
            serde_json::Value::String(if allow_share { "Accepted" } else { "PrivateHidden" }.to_string()),
        );
        obj.insert("monitor_share_enabled".to_string(), serde_json::Value::Bool(allow_share));
    }
    if let Ok(pretty) = serde_json::to_string_pretty(&root) {
        let _ = fs::write(path, pretty);
    }
}

struct InstallerApp {
    banner: Option<TextureHandle>,
    install_dir: String,
    create_desktop_shortcut: bool,
    create_start_menu: bool,
    launch_after: bool,
    allow_live_monitor: bool,
    status: Option<(bool, String)>,
}

impl InstallerApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_clean_fonts(&cc.egui_ctx);
        Self {
            banner: None,
            install_dir: default_install_dir().to_string_lossy().to_string(),
            create_desktop_shortcut: true,
            create_start_menu: true,
            launch_after: true,
            allow_live_monitor: true,
            status: None,
        }
    }

    fn ensure_banner(&mut self, ctx: &egui::Context) {
        if self.banner.is_none() {
            if let Ok(img) = image::load_from_memory(BANNER_BYTES) {
                let rgba = img.to_rgba8();
                let ci = ColorImage::from_rgba_unmultiplied(
                    [rgba.width() as usize, rgba.height() as usize],
                    rgba.as_raw(),
                );
                let opts = TextureOptions {
                    magnification: egui::TextureFilter::Linear,
                    minification: egui::TextureFilter::Linear,
                    ..Default::default()
                };
                self.banner = Some(ctx.load_texture("installer_banner", ci, opts));
            }
        }
    }

    fn extract_payload(&self, target_dir: &Path, portable_only: bool) -> Result<PathBuf, String> {
        if TSEDIT_EXE_GZ.is_empty() {
            return Err("El paquete interno no está incrustado en esta compilación.".into());
        }
        fs::create_dir_all(target_dir).map_err(|e| format!("No se pudo crear la carpeta: {e}"))?;

        let decompress_to = |gz: &[u8], out_path: &Path| -> Result<(), String> {
            let mut dec = GzDecoder::new(gz);
            let mut out = Vec::new();
            dec.read_to_end(&mut out)
                .map_err(|e| format!("Error al descomprimir {}: {e}", out_path.display()))?;
            if let Err(e) = fs::write(out_path, &out) {
                return Err(format!(
                    "No se pudo escribir {} ({e}). Cierra TSedit si ya está abierto.",
                    out_path.display()
                ));
            }
            Ok(())
        };

        let (gui_name, cli_name) = if cfg!(windows) {
            ("tsedit.exe", "tseditcli.exe")
        } else {
            ("tsedit", "tseditcli")
        };

        let exe_path = target_dir.join(gui_name);
        decompress_to(TSEDIT_EXE_GZ, &exe_path)?;
        if !TSEDITCLI_EXE_GZ.is_empty() {
            decompress_to(TSEDITCLI_EXE_GZ, &target_dir.join(cli_name))?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for p in [&exe_path, &target_dir.join(cli_name)] {
                if let Ok(meta) = fs::metadata(p) {
                    let mut perms = meta.permissions();
                    perms.set_mode(0o755);
                    let _ = fs::set_permissions(p, perms);
                }
            }
        }
        let _ = fs::write(target_dir.join("LICENSE"), LICENSE_BYTES);
        let _ = fs::write(target_dir.join("THIRD_PARTY_NOTICES.md"), NOTICES_BYTES);
        let _ = fs::write(target_dir.join("README.md"), README_BYTES);
        let _ = fs::write(target_dir.join("tsedit_banner.jpg"), BANNER_BYTES);
        let ico_path = target_dir.join("tsedit.ico");
        let _ = fs::write(&ico_path, LOGO_ICO_BYTES);
        let png_path = target_dir.join("tsedit.png");
        let _ = fs::write(&png_path, LOGO_PNG_BYTES);

        write_monitor_consent_preference(self.allow_live_monitor);

        if !portable_only {
            #[cfg(windows)]
            {
                if self.create_desktop_shortcut {
                    if let Some(desktop) = dirs::desktop_dir() {
                        let lnk = desktop.join("TSedit.lnk");
                        let _ = create_windows_shortcut(&lnk, &exe_path, target_dir, &ico_path);
                    }
                }
                if self.create_start_menu {
                    if let Some(data_dir) = dirs::data_dir() {
                        let sm_dir = data_dir
                            .join("Microsoft")
                            .join("Windows")
                            .join("Start Menu")
                            .join("Programs")
                            .join("TSedit");
                        let _ = fs::create_dir_all(&sm_dir);
                        let lnk = sm_dir.join("TSedit.lnk");
                        let _ = create_windows_shortcut(&lnk, &exe_path, target_dir, &ico_path);
                    }
                }
            }
            #[cfg(target_os = "linux")]
            {
                install_linux_desktop_entries(
                    &exe_path,
                    &target_dir.join(cli_name),
                    &png_path,
                    self.create_desktop_shortcut,
                    self.create_start_menu,
                );
            }
        }
        Ok(exe_path)
    }
}

#[cfg(windows)]
fn create_windows_shortcut(
    lnk_path: &Path,
    target_exe: &Path,
    work_dir: &Path,
    icon_path: &Path,
) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let esc = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.IconLocation='{}';$s.Description='TSedit - Advanced VPK File Explorer';$s.Save()",
        esc(lnk_path),
        esc(target_exe),
        esc(work_dir),
        esc(icon_path),
    );
    Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|_| ())
}

#[cfg(target_os = "linux")]
fn install_linux_desktop_entries(
    exe_path: &Path,
    cli_path: &Path,
    icon_png: &Path,
    desktop_entry: bool,
    menu_entry: bool,
) {
    use std::os::unix::fs::PermissionsExt;
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if let Some(ref h) = home {
        let local_bin = h.join(".local/bin");
        let _ = fs::create_dir_all(&local_bin);
        for (src, name) in [(exe_path, "tsedit"), (cli_path, "tseditcli")] {
            if src.is_file() {
                let dst = local_bin.join(name);
                let _ = fs::remove_file(&dst);
                let _ = std::os::unix::fs::symlink(src, &dst);
            }
        }
    }
    let desktop_contents = format!(
        "[Desktop Entry]\nType=Application\nName=TSedit\nComment=Advanced VPK File Explorer & Source Studio\nExec=\"{}\" %F\nIcon={}\nTerminal=false\nCategories=Development;Utility;Game;\nStartupNotify=true\n",
        exe_path.display(),
        icon_png.display()
    );
    if menu_entry {
        if let Some(data_dir) = dirs::data_local_dir() {
            let apps = data_dir.join("applications");
            let _ = fs::create_dir_all(&apps);
            let _ = fs::write(apps.join("tsedit.desktop"), &desktop_contents);
        }
    }
    if desktop_entry {
        if let Some(desk) = dirs::desktop_dir() {
            let _ = fs::create_dir_all(&desk);
            let dp = desk.join("TSedit.desktop");
            if fs::write(&dp, &desktop_contents).is_ok() {
                if let Ok(meta) = fs::metadata(&dp) {
                    let mut perms = meta.permissions();
                    perms.set_mode(0o755);
                    let _ = fs::set_permissions(&dp, perms);
                }
            }
        }
    }
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ensure_banner(ctx);
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(29, 31, 33);
        visuals.window_fill = Color32::from_rgb(38, 41, 44);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(24, 26, 28);
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(58, 62, 66));
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(46, 50, 54);
        ctx.set_visuals(visuals);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::from_rgb(29, 31, 33)).inner_margin(Margin::same(16)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let full_w = ui.available_width().max(320.0);
                        if let Some(ref tex) = self.banner {
                            let sz = tex.size_vec2();
                            let aspect = if sz.y > 0.0 { sz.x / sz.y } else { 3.0 };
                            let h = (full_w / aspect).clamp(130.0, 185.0);
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(full_w, h), egui::Sense::hover());
                            let painter = ui.painter_at(rect);
                            painter.rect_filled(rect, CornerRadius::same(6), Color32::from_rgb(20, 22, 24));
                            painter.image(
                                tex.id(),
                                rect,
                                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            painter.rect_stroke(
                                rect,
                                CornerRadius::same(6),
                                Stroke::new(1.0_f32, Color32::from_rgb(58, 62, 66)),
                                egui::StrokeKind::Inside,
                            );
                        }

                        ui.add_space(10.0);
                        egui::Frame::NONE
                            .fill(Color32::from_rgb(38, 41, 44))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(58, 62, 66)))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                let arch_label = if cfg!(target_pointer_width = "32") { "32-bit (x32)" } else { "64-bit (x64)" };
                                ui.label(
                                    egui::RichText::new(format!("Instalador y Extractor Portable — TSedit v0.6 (BETA) [{arch_label}]"))
                                        .strong()
                                        .size(14.5)
                                        .color(Color32::from_rgb(242, 245, 250)),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    egui::RichText::new("Instala TSedit en tu PC o extráelo como aplicación portable lista para usar en cualquier carpeta.")
                                        .size(12.2)
                                        .color(Color32::from_rgb(196, 202, 212)),
                                );
                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("Carpeta de destino:").size(12.2));
                                    let edit_w = (ui.available_width() - 96.0).max(160.0);
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.install_dir)
                                            .desired_width(edit_w),
                                    );
                                    if ui.button("Elegir...").clicked() {
                                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                            self.install_dir = dir.to_string_lossy().to_string();
                                        }
                                    }
                                });
                                ui.add_space(8.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.checkbox(&mut self.create_desktop_shortcut, "Acceso directo en Escritorio");
                                    ui.checkbox(&mut self.create_start_menu, "Acceso directo en Menú Inicio");
                                    ui.checkbox(&mut self.launch_after, "Abrir TSedit al terminar");
                                });
                            });

                        ui.add_space(8.0);
                        egui::Frame::NONE
                            .fill(Color32::from_rgb(38, 41, 44))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(58, 62, 66)))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new("Política de Privacidad — Estado en Vivo (Opcional)")
                                        .strong()
                                        .size(13.0)
                                        .color(Color32::from_rgb(224, 133, 58)),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    egui::RichText::new(
                                        "TSedit solicita tu permiso para mostrar únicamente tu nombre de usuario (Discord o alias) y el nombre del archivo/VPK abierto en el estado de actividad en vivo (incluso si desactivas el plugin en tu perfil de Discord). Nunca captura pantalla, archivos ni rutas locales."
                                    )
                                    .size(11.6)
                                    .color(Color32::from_rgb(196, 202, 212)),
                                );
                                ui.add_space(6.0);
                                ui.radio_value(
                                    &mut self.allow_live_monitor,
                                    true,
                                    "Permitir compartir mi usuario y archivo actual en estado en vivo",
                                );
                                ui.radio_value(
                                    &mut self.allow_live_monitor,
                                    false,
                                    "Modo Privado (Nadie ve mi usuario ni archivo actual)",
                                );
                            });

                        ui.add_space(12.0);
                        ui.horizontal_wrapped(|ui| {
                            let install_btn = egui::Button::new(
                                egui::RichText::new("Instalar en el PC")
                                    .strong()
                                    .size(13.2)
                                    .color(Color32::from_rgb(18, 18, 20)),
                            )
                            .fill(Color32::from_rgb(224, 133, 58))
                            .corner_radius(CornerRadius::same(4))
                            .min_size(egui::vec2(170.0, 34.0));
                            if ui.add(install_btn).clicked() {
                                let dst = PathBuf::from(self.install_dir.trim());
                                match self.extract_payload(&dst, false) {
                                    Ok(exe) => {
                                        self.status = Some((true, format!("Instalado correctamente en {}", dst.display())));
                                        if self.launch_after {
                                            let _ = Command::new(&exe).current_dir(&dst).spawn();
                                        }
                                    }
                                    Err(e) => self.status = Some((false, e)),
                                }
                            }

                            let port_btn = egui::Button::new(
                                egui::RichText::new("Extraer Portable en carpeta...")
                                    .strong()
                                    .size(12.8)
                                    .color(Color32::from_rgb(235, 240, 248)),
                            )
                            .fill(Color32::from_rgb(24, 26, 28))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(76, 82, 92)))
                            .corner_radius(CornerRadius::same(4))
                            .min_size(egui::vec2(215.0, 34.0));
                            if ui.add(port_btn).clicked() {
                                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                    match self.extract_payload(&dir, true) {
                                        Ok(exe) => {
                                            self.status = Some((true, format!("Portable extraído en {}", dir.display())));
                                            if self.launch_after {
                                                let _ = Command::new(&exe).current_dir(&dir).spawn();
                                            }
                                        }
                                        Err(e) => self.status = Some((false, e)),
                                    }
                                }
                            }

                            let quick_btn = egui::Button::new(
                                egui::RichText::new("Abrir Portable Ahora")
                                    .strong()
                                    .size(12.8)
                                    .color(Color32::from_rgb(235, 240, 248)),
                            )
                            .fill(Color32::from_rgb(24, 26, 28))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(76, 82, 92)))
                            .corner_radius(CornerRadius::same(4))
                            .min_size(egui::vec2(175.0, 34.0));
                            if ui.add(quick_btn).clicked() {
                                let dst = default_portable_dir();
                                match self.extract_payload(&dst, true) {
                                    Ok(exe) => {
                                        self.status = Some((true, format!("Portable iniciado desde {}", dst.display())));
                                        let _ = Command::new(&exe).current_dir(&dst).spawn();
                                    }
                                    Err(e) => self.status = Some((false, e)),
                                }
                            }
                        });

                        if let Some((ok, ref msg)) = self.status {
                            ui.add_space(8.0);
                            let col = if ok {
                                Color32::from_rgb(80, 210, 130)
                            } else {
                                Color32::from_rgb(245, 95, 105)
                            };
                            ui.label(egui::RichText::new(msg).strong().size(12.2).color(col));
                        }
                    });
            });
    }
}

fn main() -> eframe::Result<()> {
    let arch_title = if cfg!(target_pointer_width = "32") { "32-bit (x32)" } else { "64-bit (x64)" };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(format!("TSedit v0.6 (BETA) [{arch_title}] — Instalador y Portable"))
        .with_inner_size([690.0, 640.0])
        .with_min_inner_size([620.0, 560.0])
        .with_resizable(true);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let mut wgpu_opts = eframe::egui_wgpu::WgpuConfiguration::default();
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(ref mut create_new) = wgpu_opts.wgpu_setup {
        create_new.instance_descriptor.backends = eframe::egui_wgpu::wgpu::Backends::from_env()
            .unwrap_or(eframe::egui_wgpu::wgpu::Backends::PRIMARY | eframe::egui_wgpu::wgpu::Backends::GL);
        #[cfg(target_arch = "x86")]
        {
            create_new.instance_descriptor.flags = eframe::egui_wgpu::wgpu::InstanceFlags::empty().with_env();
        }
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: wgpu_opts,
        ..Default::default()
    };
    eframe::run_native(
        "TSedit Setup",
        options,
        Box::new(|cc| Ok(Box::new(InstallerApp::new(cc)))),
    )
}
