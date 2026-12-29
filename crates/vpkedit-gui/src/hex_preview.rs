use crate::dir_preview::format_size;
use crate::options::AppLanguage;
use crate::theme::{
    accent_color, border_color, cool_color, ruled_button, safe_side_panel_max_width,
    segment_button, slite_bar, text_muted, text_primary, text_secondary, well_frame,
    HL_ACCENT_SOFT, HL_HOVER, HL_PANEL, HL_WELL, LT_HOVER, LT_PANEL, LT_WELL,
};
use eframe::egui::{self, Color32, CornerRadius, Margin, Sense, Stroke, Vec2};
use std::fmt::Write as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HexTab {
    HexGrid,
    Strings,
}

pub struct ExtractedString {
    pub offset: usize,
    pub text: String,
}

pub struct HexPreview {
    file_name: String,
    data: Vec<u8>,
    cursor: usize,
    big_endian: bool,
    tab: HexTab,
    goto_input: String,
    search_input: String,
    search_matches: Vec<usize>,
    active_match: usize,
    strings: Vec<ExtractedString>,
    detected_info: String,
}

impl HexPreview {
    pub fn new() -> Self {
        Self {
            file_name: String::new(),
            data: Vec::new(),
            cursor: 0,
            big_endian: false,
            tab: HexTab::HexGrid,
            goto_input: String::new(),
            search_input: String::new(),
            search_matches: Vec::new(),
            active_match: 0,
            strings: Vec::new(),
            detected_info: String::new(),
        }
    }

    pub fn load(&mut self, name_or_path: &str, bytes: Vec<u8>) {
        self.file_name = name_or_path.rsplit('/').next().unwrap_or(name_or_path).to_string();
        self.cursor = 0;
        self.goto_input.clear();
        self.search_input.clear();
        self.search_matches.clear();
        self.active_match = 0;
        self.detected_info = analyze_binary_header(&self.file_name, &bytes);
        self.strings = extract_printable_strings(&bytes, 4, 4096);
        self.data = bytes;
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, lang: AppLanguage, icons: &crate::icons::IconAtlas, entry_path: &str) {
        let es = lang.resolve() == AppLanguage::Spanish;
        let dark = ui.visuals().dark_mode;

        if self.data.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new(if es { "Archivo binario vacío." } else { "Empty binary file." }).color(text_muted(dark)));
            });
            return;
        }

        let badge_path = if entry_path.is_empty() { self.file_name.clone() } else { entry_path.to_string() };
        let badge_name = badge_path.rsplit('/').next().unwrap_or(&badge_path).to_string();
        slite_bar(ui, "hex_slite_toolbar", dark, Some((icons, &badge_path, false, &badge_name)), |ui| {
            ui.label(
                egui::RichText::new(if es { "Visor Hexadecimal (ImHex)" } else { "Binary Hex Inspector" })
                    .strong()
                    .size(13.5)
                    .color(text_primary(dark)),
            );
            ui.separator();
            ui.label(
                egui::RichText::new(format!("{}  |  {} ({} bytes)", self.file_name, format_size(self.data.len() as u64), self.data.len()))
                    .font(egui::FontId::monospace(11.5))
                    .color(cool_color(dark)),
            );
            ui.separator();
            if ui.add(segment_button("Hex + ASCII", self.tab == HexTab::HexGrid, dark)).clicked() {
                self.tab = HexTab::HexGrid;
            }
            let str_lbl = if es {
                format!("Cadenas ({})", self.strings.len())
            } else {
                format!("Strings ({})", self.strings.len())
            };
            if ui.add(segment_button(&str_lbl, self.tab == HexTab::Strings, dark)).clicked() {
                self.tab = HexTab::Strings;
            }

            ui.separator();
            ui.label(egui::RichText::new(if es { "Ir a offset:" } else { "Go to:" }).size(11.5).color(text_secondary(dark)));
            let goto_resp = ui.add(
                egui::TextEdit::singleline(&mut self.goto_input)
                    .desired_width(96.0)
                    .hint_text("0x0000"),
            );
            if (goto_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                || ui.add(ruled_button(if es { "Ir" } else { "Go" }, dark)).clicked()
            {
                if let Some(off) = parse_hex_or_dec(&self.goto_input) {
                    if off < self.data.len() {
                        self.cursor = off;
                        self.tab = HexTab::HexGrid;
                    }
                }
            }

            ui.separator();
            ui.label(egui::RichText::new(if es { "Buscar:" } else { "Find:" }).size(11.5).color(text_secondary(dark)));
            let find_resp = ui.add(
                egui::TextEdit::singleline(&mut self.search_input)
                    .desired_width(150.0)
                    .hint_text(if es { "texto o hex (FF D8)" } else { "text or hex (FF D8)" }),
            );
            if find_resp.changed() {
                self.run_search();
            }
            if !self.search_matches.is_empty() {
                if ui.add(ruled_button(if es { "Siguiente" } else { "Next" }, dark)).clicked()
                    || (find_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                {
                    self.active_match = (self.active_match + 1) % self.search_matches.len();
                    self.cursor = self.search_matches[self.active_match];
                    self.tab = HexTab::HexGrid;
                }
                ui.label(
                    egui::RichText::new(format!("{}/{}", self.active_match + 1, self.search_matches.len()))
                        .font(egui::FontId::monospace(11.0))
                        .color(accent_color(dark)),
                );
            }

            ui.separator();
            if ui.add(ruled_button(if es { "Exportar..." } else { "Export..." }, dark)).clicked() {
                if let Some(dest) = rfd::FileDialog::new().set_file_name(&self.file_name).save_file() {
                    let _ = std::fs::write(dest, &self.data);
                }
            }
        });

        ui.add_space(4.0);

        // Right Side: ImHex-style Data Inspector + Pattern summary
        egui::SidePanel::right("hex_data_inspector")
            .resizable(true)
            .default_width(285.0)
            .min_width(240.0)
            .max_width(safe_side_panel_max_width(ui.ctx(), 240.0, 0.38, 460.0))
            .frame(
                egui::Frame::NONE
                    .fill(if dark { HL_PANEL } else { LT_PANEL })
                    .inner_margin(Margin::same(10))
                    .stroke(Stroke::new(1.0_f32, border_color(dark)))
                    .corner_radius(CornerRadius::same(4)),
            )
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(if es { "Inspector de Datos" } else { "Data Inspector" })
                            .strong()
                            .size(13.5)
                            .color(text_primary(dark)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let lbl = if self.big_endian { "Big Endian" } else { "Little Endian" };
                        if ui.add(segment_button(lbl, self.big_endian, dark)).clicked() {
                            self.big_endian = !self.big_endian;
                        }
                    });
                });
                ui.add_space(4.0);

                // Detected Format / SoundCache Header Card
                well_frame(dark).inner_margin(Margin::same(8)).show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(if es { "Firma / Estructura" } else { "Format / Header" })
                            .size(11.5)
                            .strong()
                            .color(accent_color(dark)),
                    );
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new(&self.detected_info).font(egui::FontId::monospace(11.0)).color(text_secondary(dark)));
                });

                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(format!(
                        "{}: 0x{:08X} ({})",
                        if es { "Cursor" } else { "Offset" },
                        self.cursor,
                        self.cursor
                    ))
                    .font(egui::FontId::monospace(12.0))
                    .color(cool_color(dark)),
                );
                ui.separator();

                let slice = &self.data[self.cursor.min(self.data.len())..];
                egui::ScrollArea::vertical().id_salt("hex_inspector_rows").show(ui, |ui| {
                    egui::Grid::new("hex_inspector_grid").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
                        let u8v = slice.first().copied();
                        inspector_row(ui, "u8 / i8", &u8v.map(|v| format!("{v}  (i8: {})", v as i8)).unwrap_or_else(|| "-".into()), dark);
                        inspector_row(ui, "Binary", &u8v.map(|v| format!("{v:08b}")).unwrap_or_else(|| "-".into()), dark);

                        let u16v = read_u16(slice, self.big_endian);
                        inspector_row(ui, "u16", &u16v.map(|v| format!("{v}  (0x{v:04X})")).unwrap_or_else(|| "-".into()), dark);
                        inspector_row(ui, "i16", &u16v.map(|v| format!("{}", v as i16)).unwrap_or_else(|| "-".into()), dark);

                        let u32v = read_u32(slice, self.big_endian);
                        inspector_row(ui, "u32", &u32v.map(|v| format!("{v}  (0x{v:08X})")).unwrap_or_else(|| "-".into()), dark);
                        inspector_row(ui, "i32", &u32v.map(|v| format!("{}", v as i32)).unwrap_or_else(|| "-".into()), dark);

                        let u64v = read_u64(slice, self.big_endian);
                        inspector_row(ui, "u64", &u64v.map(|v| format!("{v}")).unwrap_or_else(|| "-".into()), dark);

                        let f32v = read_f32(slice, self.big_endian);
                        inspector_row(ui, "float32", &f32v.map(|v| format!("{v:.6}")).unwrap_or_else(|| "-".into()), dark);

                        let f64v = read_f64(slice, self.big_endian);
                        inspector_row(ui, "float64", &f64v.map(|v| format!("{v:.6}")).unwrap_or_else(|| "-".into()), dark);

                        let cstr: String = slice
                            .iter()
                            .take(36)
                            .take_while(|&&b| b != 0)
                            .map(|&b| if (0x20..=0x7E).contains(&b) { b as char } else { '.' })
                            .collect();
                        inspector_row(ui, "C-String", if cstr.is_empty() { "-" } else { &cstr }, dark);
                    });
                });
            });

        // Main Area: Hex Grid OR Extracted Strings table
        egui::Frame::NONE
            .fill(if dark { HL_WELL } else { LT_WELL })
            .stroke(Stroke::new(1.0_f32, border_color(dark)))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| match self.tab {
                HexTab::HexGrid => {
                    self.render_hex_grid(ui, dark);
                }
                HexTab::Strings => {
                    self.render_strings_view(ui, es, dark);
                }
            });
    }

    fn render_hex_grid(&mut self, ui: &mut egui::Ui, dark: bool) {
        let total_rows = self.data.len().div_ceil(16);
        let row_h = 20.0_f32;
        let mono = egui::FontId::monospace(12.0);

        // Header line
        let hdr_w = ui.available_width().max(520.0);
        let (hrect, _) = ui.allocate_exact_size(Vec2::new(hdr_w, 20.0), Sense::hover());
        let hp = ui.painter_at(hrect);
        hp.text(egui::pos2(hrect.left() + 4.0, hrect.center().y), egui::Align2::LEFT_CENTER, "Offset", mono.clone(), text_muted(dark));
        let hex_start = hrect.left() + 86.0;
        for col in 0..16usize {
            let group_gap = if col >= 8 { 8.0 } else { 0.0 };
            let x = hex_start + col as f32 * 23.0 + group_gap;
            hp.text(egui::pos2(x + 8.0, hrect.center().y), egui::Align2::CENTER_CENTER, format!("{col:02X}"), mono.clone(), text_muted(dark));
        }
        let ascii_start = hex_start + 16.0 * 23.0 + 22.0;
        hp.text(egui::pos2(ascii_start, hrect.center().y), egui::Align2::LEFT_CENTER, "Decoded Text", mono.clone(), text_muted(dark));
        ui.separator();

        egui::ScrollArea::both().id_salt("hex_rows_scroll").auto_shrink([false, false]).show_rows(ui, row_h, total_rows, |ui, range| {
            for r in range {
                let base = r * 16;
                let end = (base + 16).min(self.data.len());
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(hdr_w.max(ascii_start + 160.0), row_h), Sense::click());
                if r % 2 == 1 {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::ZERO,
                        if dark { Color32::from_rgb(24, 27, 33) } else { Color32::from_rgb(236, 239, 244) },
                    );
                }

                ui.painter().text(
                    egui::pos2(rect.left() + 4.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    format!("{base:08X}"),
                    mono.clone(),
                    cool_color(dark),
                );

                let row_hex_x = rect.left() + 86.0;
                let row_ascii_x = row_hex_x + 16.0 * 23.0 + 22.0;

                for (col, &byte) in self.data[base..end].iter().enumerate() {
                    let abs_off = base + col;
                    let group_gap = if col >= 8 { 8.0 } else { 0.0 };
                    let cell_rect = egui::Rect::from_min_size(
                        egui::pos2(row_hex_x + col as f32 * 23.0 + group_gap, rect.top() + 1.0),
                        Vec2::new(21.0, row_h - 2.0),
                    );
                    let ascii_rect = egui::Rect::from_min_size(
                        egui::pos2(row_ascii_x + col as f32 * 8.2, rect.top() + 1.0),
                        Vec2::new(8.0, row_h - 2.0),
                    );

                    let is_cursor = abs_off == self.cursor;
                    let is_match = !self.search_matches.is_empty() && self.search_matches.binary_search(&abs_off).is_ok();
                    if is_cursor {
                        ui.painter().rect_filled(cell_rect, CornerRadius::same(2), accent_color(dark));
                        ui.painter().rect_filled(ascii_rect, CornerRadius::same(2), accent_color(dark));
                    } else if is_match {
                        let mbg = if dark { HL_ACCENT_SOFT } else { Color32::from_rgb(252, 237, 220) };
                        ui.painter().rect_filled(cell_rect, CornerRadius::same(2), mbg);
                    }

                    let byte_color = if is_cursor {
                        Color32::from_rgb(16, 18, 22)
                    } else if byte == 0 {
                        text_muted(dark)
                    } else if (0x20..=0x7E).contains(&byte) {
                        if dark { Color32::from_rgb(138, 206, 245) } else { Color32::from_rgb(22, 102, 178) }
                    } else {
                        text_primary(dark)
                    };

                    ui.painter().text(
                        cell_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{byte:02X}"),
                        mono.clone(),
                        byte_color,
                    );

                    let ch = if (0x20..=0x7E).contains(&byte) { byte as char } else { '.' };
                    let mut buf = [0u8; 4];
                    let ch_str = ch.encode_utf8(&mut buf);
                    ui.painter().text(
                        ascii_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        ch_str,
                        mono.clone(),
                        if is_cursor { Color32::from_rgb(16, 18, 22) } else { byte_color },
                    );
                }

                if resp.clicked() {
                    if let Some(pp) = ui.input(|i| i.pointer.interact_pos()) {
                        for col in 0..(end - base) {
                            let group_gap = if col >= 8 { 8.0 } else { 0.0 };
                            let cell_x = row_hex_x + col as f32 * 23.0 + group_gap;
                            let ascii_x = row_ascii_x + col as f32 * 8.2;
                            if (pp.x >= cell_x && pp.x <= cell_x + 22.0)
                                || (pp.x >= ascii_x && pp.x <= ascii_x + 8.2)
                            {
                                self.cursor = base + col;
                                break;
                            }
                        }
                    }
                }
            }
        });
    }

    fn render_strings_view(&mut self, ui: &mut egui::Ui, es: bool, dark: bool) {
        let row_h = 24.0_f32;
        let mono = egui::FontId::monospace(11.5);
        let mut jump: Option<usize> = None;
        egui::ScrollArea::vertical().id_salt("hex_strings_scroll").auto_shrink([false, false]).show_rows(ui, row_h, self.strings.len(), |ui, range| {
            for idx in range {
                let s = &self.strings[idx];
                let w = ui.available_width().max(300.0);
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, row_h), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(rect, CornerRadius::same(3), if dark { HL_HOVER } else { LT_HOVER });
                }
                ui.painter().text(
                    egui::pos2(rect.left() + 8.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    format!("0x{:08X}", s.offset),
                    mono.clone(),
                    cool_color(dark),
                );
                let clip = ui.painter().with_clip_rect(egui::Rect::from_min_max(
                    egui::pos2(rect.left() + 104.0, rect.top()),
                    egui::pos2(rect.right() - 8.0, rect.bottom()),
                ));
                clip.text(
                    egui::pos2(rect.left() + 104.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    &s.text,
                    mono.clone(),
                    text_primary(dark),
                );
                if resp.clicked() {
                    jump = Some(s.offset);
                }
                resp.on_hover_text(if es { "Clic para ir al offset en Hex" } else { "Click to jump to hex offset" });
            }
        });
        if let Some(off) = jump {
            self.cursor = off;
            self.tab = HexTab::HexGrid;
        }
    }

    fn run_search(&mut self) {
        self.search_matches.clear();
        self.active_match = 0;
        let q = self.search_input.trim();
        if q.is_empty() || self.data.is_empty() {
            return;
        }
        // Try parsing space-separated hex bytes first if all tokens are 2-hex digits
        let hex_pat: Option<Vec<u8>> = if q.split_whitespace().all(|t| t.len() == 2 && u8::from_str_radix(t, 16).is_ok()) {
            Some(
                q.split_whitespace()
                    .filter_map(|t| u8::from_str_radix(t, 16).ok())
                    .collect(),
            )
        } else {
            None
        };
        let pat = hex_pat.unwrap_or_else(|| q.as_bytes().to_vec());
        if pat.is_empty() || pat.len() > self.data.len() {
            return;
        }
        for i in 0..=self.data.len() - pat.len() {
            if self.data[i..i + pat.len()] == pat[..] {
                self.search_matches.push(i);
                if self.search_matches.len() >= 2000 {
                    break;
                }
            }
        }
        if let Some(&first) = self.search_matches.first() {
            self.cursor = first;
        }
    }
}

fn inspector_row(ui: &mut egui::Ui, label: &str, value: &str, dark: bool) {
    ui.label(egui::RichText::new(label).font(egui::FontId::monospace(11.5)).color(text_muted(dark)));
    ui.label(egui::RichText::new(value).font(egui::FontId::monospace(11.5)).color(text_primary(dark)));
    ui.end_row();
}

fn parse_hex_or_dec(s: &str) -> Option<usize> {
    let t = s.trim();
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        usize::from_str_radix(hex, 16).ok()
    } else {
        t.parse::<usize>().ok().or_else(|| usize::from_str_radix(t, 16).ok())
    }
}

fn read_u16(s: &[u8], be: bool) -> Option<u16> {
    let b: [u8; 2] = s.get(..2)?.try_into().ok()?;
    Some(if be { u16::from_be_bytes(b) } else { u16::from_le_bytes(b) })
}

fn read_u32(s: &[u8], be: bool) -> Option<u32> {
    let b: [u8; 4] = s.get(..4)?.try_into().ok()?;
    Some(if be { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) })
}

fn read_u64(s: &[u8], be: bool) -> Option<u64> {
    let b: [u8; 8] = s.get(..8)?.try_into().ok()?;
    Some(if be { u64::from_be_bytes(b) } else { u64::from_le_bytes(b) })
}

fn read_f32(s: &[u8], be: bool) -> Option<f32> {
    let b: [u8; 4] = s.get(..4)?.try_into().ok()?;
    Some(if be { f32::from_be_bytes(b) } else { f32::from_le_bytes(b) })
}

fn read_f64(s: &[u8], be: bool) -> Option<f64> {
    let b: [u8; 8] = s.get(..8)?.try_into().ok()?;
    Some(if be { f64::from_be_bytes(b) } else { f64::from_le_bytes(b) })
}

fn extract_printable_strings(bytes: &[u8], min_len: usize, max_count: usize) -> Vec<ExtractedString> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, &b) in bytes.iter().enumerate() {
        if (0x20..=0x7E).contains(&b) {
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(st) = start.take() {
            if i - st >= min_len {
                let text = String::from_utf8_lossy(&bytes[st..i]).into_owned();
                out.push(ExtractedString { offset: st, text });
                if out.len() >= max_count {
                    return out;
                }
            }
        }
    }
    if let Some(st) = start {
        if bytes.len() - st >= min_len && out.len() < max_count {
            out.push(ExtractedString {
                offset: st,
                text: String::from_utf8_lossy(&bytes[st..]).into_owned(),
            });
        }
    }
    out
}

fn analyze_binary_header(name: &str, bytes: &[u8]) -> String {
    let mut out = String::new();
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".cache") && bytes.len() >= 12 {
        let ver = u32::from_le_bytes(bytes[0..4].try_into().unwrap_or([0; 4]));
        let count = u32::from_le_bytes(bytes[4..8].try_into().unwrap_or([0; 4]));
        let _ = writeln!(out, "Source Sound Cache (.cache)");
        let _ = writeln!(out, "Header v{ver} | Count field: {count}");
    }
    if bytes.len() >= 4 {
        let magic = &bytes[..4];
        let label = match magic {
            b"VTF\0" => Some("Valve Texture (VTF)"),
            b"IDST" => Some("Source Studio Model (MDL)"),
            b"VBSP" => Some("Source Compiled Map (VBSP)"),
            b"RIFF" => Some("RIFF Wave Audio / AVI"),
            b"OggS" => Some("Ogg Vorbis Audio"),
            b"LZMA" => Some("LZMA Compressed Stream"),
            b"PK\x03\x04" => Some("ZIP / BSP Pak Archive"),
            _ => None,
        };
        if let Some(l) = label {
            let _ = writeln!(out, "Magic: {l}");
        } else if out.is_empty() {
            let _ = writeln!(
                out,
                "Magic: {:02X} {:02X} {:02X} {:02X}",
                magic[0], magic[1], magic[2], magic[3]
            );
        }
    }
    let _ = write!(out, "Size: {} bytes", bytes.len());
    out
}
