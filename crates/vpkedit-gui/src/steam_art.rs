use crate::theme::{accent_color, border_color, cool_color, HL_HOVER, HL_WELL, LT_HOVER, LT_WELL};
use eframe::egui::{self, Color32, ColorImage, CornerRadius, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use vpkedit_core::steam::SteamGame;

pub enum SteamCardAction {
    None,
    OpenGameDir,
    OpenWorkshopDir,
}

pub struct GameArtwork {
    pub hero: Option<(TextureHandle, [u32; 2])>,
    pub logo: Option<(TextureHandle, [u32; 2])>,
    pub icon: Option<TextureHandle>,
    pub is_light_hero: bool,
}

pub struct SteamArtCache {
    games: HashMap<u32, GameArtwork>,
}

impl SteamArtCache {
    pub fn new() -> Self {
        Self {
            games: HashMap::new(),
        }
    }

    pub fn ensure(&mut self, ctx: &egui::Context, game: &SteamGame) -> Option<&GameArtwork> {
        let app_id = game.app_id?;
        if !self.games.contains_key(&app_id) {
            let art = load_game_artwork(ctx, game, app_id);
            self.games.insert(app_id, art);
        }
        self.games.get(&app_id)
    }

    pub fn get(&self, app_id: Option<u32>) -> Option<&GameArtwork> {
        app_id.and_then(|id| self.games.get(&id))
    }
}

fn load_game_artwork(ctx: &egui::Context, game: &SteamGame, app_id: u32) -> GameArtwork {
    let mut hero = None;
    let mut logo = None;
    let mut icon = None;
    let mut is_light_hero = false;

    // Curated bundled Steam Library artwork for flagship Source Workshop titles
    match app_id {
        550 => {
            hero = load_tex_from_bytes(ctx, "steam_hero_550", include_bytes!("../../../assets/steam/library_hero.jpg"), 960);
            logo = load_tex_from_bytes(ctx, "steam_logo_550", include_bytes!("../../../assets/steam/logo_2x.png"), 512);
        }
        4000 => {
            hero = load_tex_from_bytes(ctx, "steam_hero_4000", include_bytes!("../../../assets/steam/library_hero_2x (1).jpg"), 960);
            logo = load_tex_from_bytes(ctx, "steam_logo_4000", include_bytes!("../../../assets/steam/logo_2x (1).png"), 512);
        }
        220 => {
            hero = load_tex_from_bytes(ctx, "steam_hero_220", include_bytes!("../../../assets/steam/library_hero_2x (2).jpg"), 960);
            logo = load_tex_from_bytes(ctx, "steam_logo_220", include_bytes!("../../../assets/steam/logo_2x (2).png"), 512);
            is_light_hero = true;
        }
        _ => {}
    }

    // Dynamic fallback from local Windows Steam librarycache/<app_id>
    if let Some(ref lc_dir) = game.library_cache_dir {
        let mut files = Vec::new();
        collect_cache_files(lc_dir, 0, &mut files);

        if hero.is_none() {
            let hero_path = files
                .iter()
                .find(|p| {
                    let n = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                    n == "library_hero.jpg" || (n.contains("library_hero") && !n.contains("blur"))
                })
                .or_else(|| {
                    files.iter().find(|p| {
                        let n = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                        n == "library_header.jpg" || n == "header.jpg"
                    })
                });
            if let Some(p) = hero_path {
                if let Ok(bytes) = fs::read(p) {
                    hero = load_tex_from_bytes(ctx, &format!("steam_hero_{app_id}"), &bytes, 960);
                }
            }
        }

        if logo.is_none() {
            if let Some(p) = files.iter().find(|p| {
                let n = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                n == "logo.png" || n.starts_with("logo") && n.ends_with(".png")
            }) {
                if let Ok(bytes) = fs::read(p) {
                    logo = load_tex_from_bytes(ctx, &format!("steam_logo_{app_id}"), &bytes, 512);
                }
            }
        }

        if icon.is_none() {
            // Small square icon hash JPEG in librarycache
            if let Some(p) = files.iter().find(|p| {
                let n = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                let len = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                n.ends_with(".jpg") && n.len() > 24 && len > 500 && len < 20_000
            }) {
                if let Ok(bytes) = fs::read(p) {
                    icon = load_tex_from_bytes(ctx, &format!("steam_ico_{app_id}"), &bytes, 64).map(|(t, _)| t);
                }
            }
        }
    }

    GameArtwork {
        hero,
        logo,
        icon,
        is_light_hero,
    }
}

fn collect_cache_files(dir: &Path, depth: u32, out: &mut Vec<std::path::PathBuf>) {
    if depth > 2 {
        return;
    }
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                collect_cache_files(&p, depth + 1, out);
            } else if p.is_file() {
                out.push(p);
            }
        }
    }
}

fn load_tex_from_bytes(
    ctx: &egui::Context,
    name: &str,
    bytes: &[u8],
    max_w: u32,
) -> Option<(TextureHandle, [u32; 2])> {
    let img = image::load_from_memory(bytes).ok()?;
    let w = img.width().max(1);
    let h = img.height().max(1);
    let scaled = if w > max_w {
        let nh = ((h as u64 * max_w as u64) / w as u64).max(1) as u32;
        img.resize_exact(max_w, nh, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = scaled.to_rgba8();
    let dims = [rgba.width(), rgba.height()];
    let ci = ColorImage::from_rgba_unmultiplied([dims[0] as usize, dims[1] as usize], rgba.as_raw());
    Some((ctx.load_texture(name, ci, TextureOptions::LINEAR), dims))
}

pub fn draw_steam_library_card(
    ui: &mut egui::Ui,
    game: &SteamGame,
    art: Option<&GameArtwork>,
    workshop_lbl: &str,
    dark: bool,
) -> SteamCardAction {
    let w = ui.available_width().max(240.0);
    let h = 152.0_f32;
    let (rect, card_resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let p = ui.painter_at(rect);

    // Base card fill
    let fallback_bg = Color32::from_rgb(24, 28, 36);
    p.rect_filled(rect, CornerRadius::same(6), fallback_bg);

    // Hero background image with AspectFill UV crop
    if let Some((ref tex, dims)) = art.and_then(|a| a.hero.as_ref()) {
        let img_aspect = dims[0] as f32 / (dims[1].max(1) as f32);
        let box_aspect = rect.width() / rect.height().max(1.0);
        let uv = if img_aspect > box_aspect {
            let keep = (box_aspect / img_aspect).clamp(0.1, 1.0);
            let pad = (1.0 - keep) * 0.5;
            Rect::from_min_max(Pos2::new(pad, 0.0), Pos2::new(1.0 - pad, 1.0))
        } else {
            let keep = (img_aspect / box_aspect).clamp(0.1, 1.0);
            let pad = (1.0 - keep) * 0.5;
            Rect::from_min_max(Pos2::new(0.0, pad), Pos2::new(1.0, 1.0 - pad))
        };
        p.image(tex.id(), rect, uv, Color32::WHITE);
    }

    let is_light_hero = art.map(|a| a.is_light_hero).unwrap_or(false);

    // Steam cinematic gradient scrim over hero artwork
    let footer_h = 36.0_f32;
    let body_rect = Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.bottom() - footer_h));
    {
        let (left_col, right_col) = if is_light_hero {
            (
                Color32::from_rgba_unmultiplied(235, 240, 246, 175),
                Color32::from_rgba_unmultiplied(235, 240, 246, 12),
            )
        } else {
            (
                Color32::from_rgba_unmultiplied(12, 15, 21, 210),
                Color32::from_rgba_unmultiplied(12, 15, 21, 45),
            )
        };
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(body_rect.left_top(), left_col);
        mesh.colored_vertex(body_rect.right_top(), right_col);
        mesh.colored_vertex(body_rect.right_bottom(), Color32::from_rgba_unmultiplied(12, 15, 21, 145));
        mesh.colored_vertex(body_rect.left_bottom(), left_col);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(mesh));
    }

    // Top-right AppID / Workshop pill
    let tag_text = match game.app_id {
        Some(id) => format!("STEAM  #{id}"),
        None => "WORKSHOP".to_string(),
    };
    let tag_rect = Rect::from_min_size(Pos2::new(rect.right() - 102.0, rect.top() + 10.0), Vec2::new(92.0, 20.0));
    p.rect_filled(tag_rect, CornerRadius::same(3), Color32::from_rgba_unmultiplied(16, 20, 28, 195));
    p.rect_stroke(tag_rect, CornerRadius::same(3), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(111, 179, 235, 110)), egui::StrokeKind::Inside);
    p.text(
        tag_rect.center(),
        egui::Align2::CENTER_CENTER,
        tag_text,
        egui::FontId::monospace(10.0),
        cool_color(true),
    );

    // Logo PNG overlay in upper/center-left region (Steam Library Hero style)
    if let Some((ref logo_tex, dims)) = art.and_then(|a| a.logo.as_ref()) {
        let max_w = (rect.width() * 0.56).clamp(110.0, 210.0);
        let max_h = 68.0_f32;
        let aspect = dims[0] as f32 / (dims[1].max(1) as f32);
        let (lw, lh) = if max_w / max_h > aspect {
            (max_h * aspect, max_h)
        } else {
            (max_w, max_w / aspect)
        };
        let logo_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 16.0, body_rect.center().y - lh * 0.5),
            Vec2::new(lw, lh),
        );
        p.image(
            logo_tex.id(),
            logo_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        p.text(
            Pos2::new(rect.left() + 16.0, body_rect.center().y),
            egui::Align2::LEFT_CENTER,
            &game.name,
            egui::FontId::proportional(20.0),
            Color32::from_rgb(240, 244, 248),
        );
    }

    // Dark Steam Library bottom metadata & actions footer bar
    let footer_rect = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - footer_h), rect.max);
    p.rect_filled(footer_rect, CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, Color32::from_rgba_unmultiplied(18, 21, 27, 238));
    p.line_segment(
        [Pos2::new(footer_rect.left(), footer_rect.top()), Pos2::new(footer_rect.right(), footer_rect.top())],
        Stroke::new(1.0_f32, Color32::from_rgb(48, 55, 68)),
    );

    let mut name_x = footer_rect.left() + 12.0;
    if let Some(ref ico) = art.and_then(|a| a.icon.as_ref()) {
        let irec = Rect::from_center_size(Pos2::new(name_x + 9.0, footer_rect.center().y), Vec2::splat(20.0));
        p.image(ico.id(), irec, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        name_x = irec.right() + 8.0;
    }

    let mut action = SteamCardAction::None;
    let ws_rect = Rect::from_min_size(Pos2::new(footer_rect.right() - 88.0, footer_rect.center().y - 11.0), Vec2::new(78.0, 22.0));
    let ws_resp = ui.interact(ws_rect, ui.make_persistent_id(("steam_ws_btn", game.app_id)), Sense::click());
    let ws_hot = ws_resp.hovered();
    p.rect_filled(
        ws_rect,
        CornerRadius::same(3),
        if ws_hot { Color32::from_rgb(35, 86, 134) } else { Color32::from_rgb(28, 42, 62) },
    );
    p.rect_stroke(
        ws_rect,
        CornerRadius::same(3),
        Stroke::new(1.0_f32, if ws_hot { cool_color(true) } else { Color32::from_rgb(64, 114, 168) }),
        egui::StrokeKind::Inside,
    );
    p.text(
        ws_rect.center(),
        egui::Align2::CENTER_CENTER,
        workshop_lbl,
        egui::FontId::proportional(11.0),
        Color32::from_rgb(220, 236, 252),
    );
    if ws_resp.clicked() {
        action = SteamCardAction::OpenWorkshopDir;
    }
    let ws_right = ws_rect.left() - 8.0;

    let clipped = p.with_clip_rect(Rect::from_min_max(
        Pos2::new(name_x, footer_rect.top()),
        Pos2::new(ws_right.max(name_x + 30.0), footer_rect.bottom()),
    ));
    clipped.text(
        Pos2::new(name_x, footer_rect.center().y),
        egui::Align2::LEFT_CENTER,
        &game.name,
        egui::FontId::proportional(13.0),
        Color32::from_rgb(232, 236, 242),
    );

    // Outer card border (accent on hover)
    let card_border = if card_resp.hovered() {
        accent_color(dark)
    } else {
        border_color(dark)
    };
    p.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(if card_resp.hovered() { 1.5_f32 } else { 1.0_f32 }, card_border),
        egui::StrokeKind::Inside,
    );

    if matches!(action, SteamCardAction::None) && card_resp.clicked() {
        action = SteamCardAction::OpenGameDir;
    }
    card_resp.on_hover_text(game.install_dir.display().to_string());
    action
}

#[allow(dead_code)]
pub fn draw_steam_sidebar_row(
    ui: &mut egui::Ui,
    game: &SteamGame,
    art: Option<&GameArtwork>,
    dark: bool,
) -> egui::Response {
    let w = ui.available_width().max(64.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 56.0), Sense::click());
    let bg = if resp.hovered() {
        if dark { HL_HOVER } else { LT_HOVER }
    } else if dark {
        HL_WELL
    } else {
        LT_WELL
    };
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::same(8), bg);

    // Left sidebar shows ONLY the square game logo cleanly centered (no hero background, no wordmark text)
    let tile_rect = Rect::from_center_size(rect.center(), Vec2::splat(42.0));
    if let Some(ref ico) = art.and_then(|a| a.icon.as_ref()) {
        if !dark {
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            p.image(
                ico.id(),
                tile_rect.translate(Vec2::new(1.2, 1.6)).expand(0.6),
                uv,
                Color32::from_rgba_unmultiplied(0, 0, 0, 72),
            );
        }
        p.image(
            ico.id(),
            tile_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        p.rect_filled(
            tile_rect,
            CornerRadius::same(6),
            if dark { Color32::from_rgb(38, 44, 56) } else { Color32::from_rgb(206, 214, 226) },
        );
    }

    p.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(
            if resp.hovered() { 1.4_f32 } else { 1.0_f32 },
            if resp.hovered() { accent_color(dark) } else { border_color(dark) },
        ),
        egui::StrokeKind::Inside,
    );

    resp.on_hover_text(format!("{}\n{}", game.name, game.install_dir.display()))
}
