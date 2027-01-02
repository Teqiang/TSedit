#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("TSedit supports Windows (7/10/11) and Linux.");

mod app;
mod asset_context;
mod audio_preview;
mod bsp_preview;
mod dialogs;
mod dir_preview;
mod discord_rpc;
mod dll_preview;
mod dmx_preview;
mod hex_preview;
mod i18n;
mod icons;
mod image_preview;
mod mdl_panels;
mod mdl_preview;
mod options;
mod pcf_preview;
mod res_preview;
mod steam_art;
mod text_preview;
mod texture_preview;
mod theme;
mod tree;
mod updater;
mod vcrypt_preview;
mod video_preview;
mod vtf_image_editor;

use crate::app::VpkEditApp;
use eframe::egui;
use std::path::PathBuf;
use std::sync::Arc;

fn load_app_icon() -> Option<Arc<egui::IconData>> {
    let img = image::load_from_memory(include_bytes!("../../../assets/logo.png")).ok()?;
    let rgba = img.to_rgba8();
    Some(Arc::new(egui::IconData {
        rgba: rgba.as_raw().clone(),
        width: rgba.width(),
        height: rgba.height(),
    }))
}

fn main() -> eframe::Result<()> {
    let initial_paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("TSedit")
        .with_maximized(true)
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([1024.0, 680.0]);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let mut wgpu_opts = eframe::egui_wgpu::WgpuConfiguration::default();
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(ref mut create_new) = wgpu_opts.wgpu_setup {
        // Ensure Windows 7 (Vulkan / OpenGL fallback when DX12 unavailable), Windows 10/11, and Linux all initialize reliably
        create_new.instance_descriptor.backends = eframe::egui_wgpu::wgpu::Backends::from_env()
            .unwrap_or(eframe::egui_wgpu::wgpu::Backends::PRIMARY | eframe::egui_wgpu::wgpu::Backends::GL);
        #[cfg(target_arch = "x86")]
        {
            // Avoid 32-bit Vulkan debug-utils callback alignment panics in wgpu-hal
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
        "TSedit",
        options,
        Box::new(|cc| Ok(Box::new(VpkEditApp::new(cc, initial_paths)))),
    )
}
