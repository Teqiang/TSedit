use crate::i18n::tr;
use crate::options::AppLanguage;
use crate::theme::{
    accent_button, accent_color, border_color, cool_color, ruled_button, segment_button,
    slite_bar, text_muted, text_primary, text_secondary, well_frame, HL_BAD, HL_OK, HL_PANEL,
    LT_PANEL,
};
use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke};
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextLang {
    KeyValues,
    Squirrel,
    Lua,
    Structured,
    Plain,
}

impl TextLang {
    fn from_ext(ext: &str) -> Self {
        let lower = ext.to_ascii_lowercase();
        if TextPreview::is_keyvalues_ext(&lower) {
            Self::KeyValues
        } else if matches!(lower.as_str(), ".nut" | ".gnut") {
            Self::Squirrel
        } else if matches!(lower.as_str(), ".lua" | ".gm") {
            Self::Lua
        } else if matches!(
            lower.as_str(),
            ".json" | ".toml" | ".ini" | ".yml" | ".yaml" | ".xml" | ".html" | ".htm" | ".css"
        ) {
            Self::Structured
        } else {
            Self::Plain
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::KeyValues => "Source KeyValues / VMT",
            Self::Squirrel => "Squirrel VScript",
            Self::Lua => "Lua / GLua",
            Self::Structured => "JSON / Config / Markup",
            Self::Plain => "Texto / Notas",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VpkValidationResult {
    pub ok: bool,
    pub message_es: String,
    pub message_en: String,
}

pub struct TextPreview {
    text: String,
    original_text: String,
    extension: String,
    editing: bool,
    read_only: bool,
    pending_save: Option<String>,
    pending_reload: bool,

    // Code editor state
    word_wrap: bool,
    show_whitespace: bool,
    font_size: f32,
    use_crlf: bool,
    show_find: bool,
    show_goto: bool,
    show_notes_panel: bool,
    find_query: String,
    replace_query: String,
    find_case_sensitive: bool,
    find_match_idx: usize,
    goto_line_input: String,
    scroll_to_line: Option<usize>,
    bookmarks: BTreeSet<usize>,
    validation: Option<VpkValidationResult>,

    // Persistent Scratchpad / Modding Notes
    notes_text: String,
    notes_loaded: bool,
    notes_dirty: bool,
}

impl TextPreview {
    pub fn new() -> Self {
        Self {
            text: String::new(),
            original_text: String::new(),
            extension: String::new(),
            editing: false,
            read_only: true,
            pending_save: None,
            pending_reload: false,
            word_wrap: false,
            show_whitespace: false,
            font_size: 13.0,
            use_crlf: true,
            show_find: false,
            show_goto: false,
            show_notes_panel: false,
            find_query: String::new(),
            replace_query: String::new(),
            find_case_sensitive: false,
            find_match_idx: 0,
            goto_line_input: String::new(),
            scroll_to_line: None,
            bookmarks: BTreeSet::new(),
            validation: None,
            notes_text: String::new(),
            notes_loaded: false,
            notes_dirty: false,
        }
    }

    pub fn set_text(&mut self, text: String, ext: String, read_only: bool) {
        self.use_crlf = text.contains("\r\n") || !text.contains('\n');
        self.text = text.clone();
        self.original_text = text;
        self.extension = ext;
        self.read_only = read_only;
        self.editing = false;
        self.bookmarks.clear();
        self.validation = None;
        self.find_match_idx = 0;
        self.scroll_to_line = None;
    }

    pub fn is_dirty(&self) -> bool {
        !self.read_only && (self.pending_save.is_some() || (self.editing && self.text != self.original_text))
    }

    pub fn commit_pending_bytes(&mut self) -> Option<Vec<u8>> {
        if let Some(s) = self.pending_save.take() {
            return Some(s.into_bytes());
        }
        if !self.read_only && self.editing && self.text != self.original_text {
            self.editing = false;
            self.original_text = self.text.clone();
            return Some(self.text.as_bytes().to_vec());
        }
        None
    }

    pub fn take_save(&mut self) -> Option<String> {
        self.pending_save.take()
    }

    pub fn take_reload(&mut self) -> bool {
        let r = self.pending_reload;
        self.pending_reload = false;
        r
    }

    pub fn is_keyvalues_ext(ext: &str) -> bool {
        matches!(
            ext,
            ".vmf"
                | ".vmm"
                | ".vmx"
                | ".vmt"
                | ".vcd"
                | ".fgd"
                | ".qc"
                | ".qci"
                | ".smd"
                | ".kv"
                | ".kv3"
                | ".res"
                | ".vdf"
                | ".acf"
                | ".bns"
                | ".zpc"
                | ".zpdata"
                | ".edt"
                | ".vbsp"
                | ".rad"
                | ".gi"
                | ".rc"
                | ".lst"
                | ".cfg"
                | ".scr"
                | ".dlg"
                | ".lip"
                | ".pop"
                | ".set"
                | ".vfe"
                | ".tbl"
        )
    }

    fn ensure_notes_loaded(&mut self) {
        if self.notes_loaded {
            return;
        }
        self.notes_loaded = true;
        if let Some(p) = notes_file_path() {
            if let Ok(txt) = std::fs::read_to_string(p) {
                self.notes_text = txt;
            }
        }
    }

    fn save_notes_to_disk(&mut self) {
        if let Some(p) = notes_file_path() {
            if let Some(parent) = p.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if std::fs::write(p, &self.notes_text).is_ok() {
                self.notes_dirty = false;
            }
        }
    }

    pub fn validate_for_vpk(&self) -> VpkValidationResult {
        validate_vpk_text(&self.text, &self.extension)
    }

    pub fn convert_eol(&mut self, crlf: bool) {
        self.use_crlf = crlf;
        let normalized = self.text.replace("\r\n", "\n");
        self.text = if crlf {
            normalized.replace('\n', "\r\n")
        } else {
            normalized
        };
    }

    pub fn trim_trailing_whitespace(&mut self) {
        let eol = if self.use_crlf { "\r\n" } else { "\n" };
        let ended_nl = self.text.ends_with('\n');
        let mut out: Vec<&str> = self
            .text
            .lines()
            .map(|l| l.trim_end_matches([' ', '\t', '\r']))
            .collect();
        let mut joined = out.join(eol);
        if ended_nl && !joined.is_empty() {
            joined.push_str(eol);
        }
        out.clear();
        self.text = joined;
    }

    pub fn replace_all_matches(&mut self) -> usize {
        if self.find_query.is_empty() {
            return 0;
        }
        let matches = find_match_ranges(&self.text, &self.find_query, self.find_case_sensitive);
        if matches.is_empty() {
            return 0;
        }
        let mut out = String::with_capacity(self.text.len());
        let mut last = 0usize;
        for (s, e) in &matches {
            out.push_str(&self.text[last..*s]);
            out.push_str(&self.replace_query);
            last = *e;
        }
        out.push_str(&self.text[last..]);
        self.text = out;
        matches.len()
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, lang: AppLanguage, icons: &crate::icons::IconAtlas, entry_path: &str) {
        self.ensure_notes_loaded();
        let s = tr(lang);
        let es = lang.resolve() == AppLanguage::Spanish;
        let dark = ui.visuals().dark_mode;
        let tlang = TextLang::from_ext(&self.extension);
        let has_bom = self.text.starts_with('\u{FEFF}');
        let dirty = self.text != self.original_text;
        let line_count = self.text.split('\n').count().max(1);

        // Keyboard shortcuts (Ctrl+F, Ctrl+H, Ctrl+G, Ctrl+S, F2, F3)
        ui.input(|i| {
            if i.modifiers.ctrl && i.key_pressed(egui::Key::F) {
                self.show_find = true;
            }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::H) {
                self.show_find = true;
                if !self.read_only {
                    self.editing = true;
                }
            }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::G) {
                self.show_goto = !self.show_goto;
            }
            if !self.read_only && self.editing && i.modifiers.ctrl && i.key_pressed(egui::Key::S) {
                self.editing = false;
                self.original_text = self.text.clone();
                self.pending_save = Some(self.text.clone());
            }
            if i.key_pressed(egui::Key::F2) && !self.bookmarks.is_empty() {
                let first = *self.bookmarks.iter().next().unwrap();
                self.scroll_to_line = Some(first);
            }
            if i.key_pressed(egui::Key::F3) && self.show_find {
                let count = find_match_ranges(&self.text, &self.find_query, self.find_case_sensitive).len();
                if count > 0 {
                    if i.modifiers.shift {
                        self.find_match_idx = (self.find_match_idx + count - 1) % count;
                    } else {
                        self.find_match_idx = (self.find_match_idx + 1) % count;
                    }
                    if let Some(&(start, _)) = find_match_ranges(&self.text, &self.find_query, self.find_case_sensitive).get(self.find_match_idx) {
                        self.scroll_to_line = Some(line_of_offset(&self.text, start));
                    }
                }
            }
        });

        let badge_name = entry_path.rsplit('/').next().unwrap_or(entry_path);
        // Single-row horizontal SLITE Toolbar (Editar, Buscar, Ir a línea, Notas, Validar, Espacios, EOL, A-/A+)
        slite_bar(ui, "text_slite_toolbar", dark, Some((icons, entry_path, false, badge_name)), |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            if !self.read_only {
                if !self.editing {
                    if ui.add(accent_button(s.menu_edit)).clicked() {
                        self.editing = true;
                    }
                } else {
                    if ui.add(accent_button(s.text_save_to_pack)).clicked() {
                        self.editing = false;
                        self.original_text = self.text.clone();
                        self.pending_save = Some(self.text.clone());
                    }
                    if ui.add(ruled_button(s.dlg_cancel, dark)).clicked() {
                        self.editing = false;
                        self.text = self.original_text.clone();
                        self.pending_reload = true;
                    }
                    if dirty {
                        ui.colored_label(cool_color(dark), s.text_modified);
                    }
                }
            } else {
                ui.label(egui::RichText::new(s.text_read_only).color(text_muted(dark)));
            }

            ui.separator();
            if ui
                .add(segment_button(if es { "Buscar" } else { "Find" }, self.show_find, dark))
                .on_hover_text("Ctrl+F")
                .clicked()
            {
                self.show_find = !self.show_find;
            }
            if ui
                .add(segment_button(if es { "Ir a línea" } else { "Go to line" }, self.show_goto, dark))
                .on_hover_text("Ctrl+G")
                .clicked()
            {
                self.show_goto = !self.show_goto;
            }
            if ui
                .add(segment_button(if es { "Notas VPK" } else { "VPK Notes" }, self.show_notes_panel, dark))
                .clicked()
            {
                self.show_notes_panel = !self.show_notes_panel;
            }
            if ui
                .add(ruled_button(if es { "Validar { }" } else { "Validate { }" }, dark))
                .on_hover_text(if es {
                    "Comprueba llaves { }, comillas \"\" y BOM UTF-8 antes de empaquetar el VPK"
                } else {
                    "Checks balanced { } braces, quotes \"\", and UTF-8 BOM before packing VPK"
                })
                .clicked()
            {
                self.validation = Some(self.validate_for_vpk());
            }

            ui.separator();
            if ui
                .add(segment_button(if es { "Ajuste línea" } else { "Word Wrap" }, self.word_wrap, dark))
                .clicked()
            {
                self.word_wrap = !self.word_wrap;
            }
            if ui
                .add(segment_button(if es { "Espacios ¶" } else { "Whitespace ¶" }, self.show_whitespace, dark))
                .clicked()
            {
                self.show_whitespace = !self.show_whitespace;
            }

            let eol_lbl = if self.use_crlf { "EOL: CRLF (Win)" } else { "EOL: LF (Unix)" };
            if ui
                .add_enabled(self.editing, ruled_button(eol_lbl, dark))
                .on_hover_text(if es {
                    "Alternar saltos de línea Windows (CRLF) / Unix (LF) para compatibilidad Source"
                } else {
                    "Convert line endings between Windows CRLF and Unix LF"
                })
                .clicked()
            {
                self.convert_eol(!self.use_crlf);
            }

            if self.editing {
                if ui
                    .add(ruled_button(if es { "Limpiar espacios" } else { "Trim Spaces" }, dark))
                    .clicked()
                {
                    self.trim_trailing_whitespace();
                }
                if ui
                    .add(ruled_button(if es { "Ordenar A-Z" } else { "Sort A-Z" }, dark))
                    .clicked()
                {
                    let eol = if self.use_crlf { "\r\n" } else { "\n" };
                    let mut lines: Vec<&str> = self.text.lines().collect();
                    lines.sort_by_key(|l| l.to_ascii_lowercase());
                    self.text = lines.join(eol);
                }
                if has_bom && ui.add(ruled_button(if es { "Quitar BOM" } else { "Strip BOM" }, dark)).clicked() {
                    self.text = self.text.trim_start_matches('\u{FEFF}').to_string();
                }
            }

            ui.separator();
            if ui.add(ruled_button("A-", dark)).clicked() {
                self.font_size = (self.font_size - 1.0).clamp(10.0, 24.0);
            }
            ui.label(egui::RichText::new(format!("{:.0}px", self.font_size)).monospace().size(11.0));
            if ui.add(ruled_button("A+", dark)).clicked() {
                self.font_size = (self.font_size + 1.0).clamp(10.0, 24.0);
            }

            if let Some(ref val) = self.validation {
                ui.separator();
                let msg = if es { &val.message_es } else { &val.message_en };
                ui.colored_label(if val.ok { HL_OK } else { HL_BAD }, msg);
            }

            ui.separator();
            ui.label(
                egui::RichText::new(format!(
                    "{} {}  |  {} {}  |  {}",
                    line_count,
                    s.text_lines,
                    self.text.len(),
                    s.text_bytes,
                    tlang.label(),
                ))
                .font(egui::FontId::monospace(11.0))
                .color(text_secondary(dark)),
            );
        });

        // Collapsible Find & Replace Bar (Ctrl+F / Ctrl+H)
        if self.show_find {
            well_frame(dark)
                .inner_margin(Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    let matches = find_match_ranges(&self.text, &self.find_query, self.find_case_sensitive);
                    if self.find_match_idx >= matches.len() {
                        self.find_match_idx = 0;
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(if es { "Buscar:" } else { "Find:" }).size(11.5));
                        let f_resp = ui.add(
                            egui::TextEdit::singleline(&mut self.find_query)
                                .desired_width(170.0)
                                .hint_text(if es { "Texto..." } else { "Text..." }),
                        );
                        if ui.add(segment_button("Aa", self.find_case_sensitive, dark)).on_hover_text(if es { "Distinguir mayúsculas" } else { "Match case" }).clicked() {
                            self.find_case_sensitive = !self.find_case_sensitive;
                        }
                        if (ui.add(ruled_button("<", dark)).clicked()) && !matches.is_empty() {
                            self.find_match_idx = (self.find_match_idx + matches.len() - 1) % matches.len();
                            self.scroll_to_line = Some(line_of_offset(&self.text, matches[self.find_match_idx].0));
                        }
                        let enter = f_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if (ui.add(ruled_button(">", dark)).clicked() || enter) && !matches.is_empty() {
                            self.find_match_idx = (self.find_match_idx + 1) % matches.len();
                            self.scroll_to_line = Some(line_of_offset(&self.text, matches[self.find_match_idx].0));
                        }
                        let status = if self.find_query.is_empty() {
                            String::new()
                        } else if matches.is_empty() {
                            if es { "0 coincidencias".into() } else { "0 matches".into() }
                        } else {
                            format!("{}/{}", self.find_match_idx + 1, matches.len())
                        };
                        if !status.is_empty() {
                            ui.label(egui::RichText::new(status).monospace().size(11.0).color(if matches.is_empty() { HL_BAD } else { cool_color(dark) }));
                        }

                        if self.editing {
                            ui.separator();
                            ui.label(egui::RichText::new(if es { "Reemplazar:" } else { "Replace:" }).size(11.5));
                            ui.add(egui::TextEdit::singleline(&mut self.replace_query).desired_width(140.0));
                            if ui.add(ruled_button(if es { "Uno" } else { "One" }, dark)).clicked() && !matches.is_empty() {
                                let (s0, e0) = matches[self.find_match_idx];
                                self.text.replace_range(s0..e0, &self.replace_query);
                            }
                            if ui.add(ruled_button(if es { "Todos" } else { "All" }, dark)).clicked() {
                                self.replace_all_matches();
                            }
                        }
                    });
                });
        }

        // Collapsible Go-To-Line (Ctrl+G)
        if self.show_goto {
            well_frame(dark)
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(if es { "Ir a línea (1..N):" } else { "Go to line (1..N):" }).size(11.5));
                        let r = ui.add(egui::TextEdit::singleline(&mut self.goto_line_input).desired_width(80.0));
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if ui.add(ruled_button(if es { "Ir" } else { "Go" }, dark)).clicked() || enter {
                            if let Ok(n) = self.goto_line_input.trim().parse::<usize>() {
                                self.scroll_to_line = Some(n.clamp(1, line_count));
                            }
                        }
                    });
                });
        }

        ui.separator();

        // Optional Right Panel: Notes & Source VPK Snippets
        if self.show_notes_panel {
            egui::SidePanel::right("npp_notes_panel")
                .resizable(true)
                .default_width(270.0)
                .min_width(220.0)
                .max_width(380.0)
                .frame(
                    egui::Frame::NONE
                        .fill(if dark { HL_PANEL } else { LT_PANEL })
                        .inner_margin(Margin::same(8))
                        .stroke(Stroke::new(1.0_f32, border_color(dark)))
                        .corner_radius(CornerRadius::same(4)),
                )
                .show_inside(ui, |ui| {
                    ui.label(
                        egui::RichText::new(if es { "Notas y Plantillas VPK" } else { "Notes & VPK Snippets" })
                            .strong()
                            .size(13.0)
                            .color(accent_color(dark)),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(if es {
                            "Bloc de notas rápido (guardado local):"
                        } else {
                            "Quick scratchpad (saved locally):"
                        })
                        .size(11.0)
                        .color(text_secondary(dark)),
                    );
                    let resp = ui.add(
                        egui::TextEdit::multiline(&mut self.notes_text)
                            .desired_rows(7)
                            .desired_width(f32::INFINITY)
                            .font(egui::TextStyle::Monospace),
                    );
                    if resp.changed() {
                        self.notes_dirty = true;
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                self.notes_dirty,
                                ruled_button(if es { "Guardar notas" } else { "Save notes" }, dark),
                            )
                            .clicked()
                        {
                            self.save_notes_to_disk();
                        }
                        if self.editing && !self.notes_text.trim().is_empty() {
                            if ui.add(ruled_button(if es { "Insertar al texto" } else { "Insert in file" }, dark)).clicked() {
                                if !self.text.is_empty() && !self.text.ends_with('\n') {
                                    self.text.push_str(if self.use_crlf { "\r\n" } else { "\n" });
                                }
                                self.text.push_str(&self.notes_text);
                            }
                        }
                    });

                    ui.separator();
                    ui.label(
                        egui::RichText::new(if es {
                            "Plantillas compatibles con VPK:"
                        } else {
                            "VPK-Ready Source Templates:"
                        })
                        .strong()
                        .size(11.5)
                        .color(text_primary(dark)),
                    );
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical().id_salt("npp_tpl_scroll").show(ui, |ui| {
                        for &(title, snippet) in source_vpk_templates() {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(title).size(11.5).color(text_secondary(dark)));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if self.editing {
                                        if ui.add(ruled_button("+", dark)).on_hover_text(if es { "Añadir al archivo actual" } else { "Append to current file" }).clicked() {
                                            if !self.text.is_empty() && !self.text.ends_with('\n') {
                                                self.text.push_str(if self.use_crlf { "\r\n" } else { "\n" });
                                            }
                                            self.text.push_str(snippet);
                                        }
                                    } else if ui.add(ruled_button(if es { "Copiar" } else { "Copy" }, dark)).clicked() {
                                        ui.ctx().copy_text(snippet.to_string());
                                    }
                                });
                            });
                            ui.add_space(2.0);
                        }
                    });
                });
        }

        // Main Code Editor Surface with clickable Line Number / Bookmark Gutter
        let show_ws = self.show_whitespace;
        let font_sz = self.font_size;
        let find_q = if self.show_find { self.find_query.clone() } else { String::new() };
        let find_cs = self.find_case_sensitive;
        let wrap_w_override = self.word_wrap;
        let target_line_scroll = self.scroll_to_line.take();

        let mut scroll = egui::ScrollArea::both().id_salt("npp_code_scroll").auto_shrink([false, false]);
        if let Some(target_l) = target_line_scroll {
            let line_h = font_sz * 1.35;
            scroll = scroll.vertical_scroll_offset(((target_l.saturating_sub(1)) as f32 * line_h - 40.0).max(0.0));
        }

        scroll.show(ui, |ui| {
            ui.horizontal_top(|ui| {
                // Interactive Line Numbers + Bookmark Gutter
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for n in 1..=line_count {
                        let marked = self.bookmarks.contains(&n);
                        let label = if marked {
                            format!("●{n:>4}")
                        } else {
                            format!(" {n:>4}")
                        };
                        let resp = ui.add(
                            egui::Label::new(
                                egui::RichText::new(label)
                                    .font(egui::FontId::monospace(font_sz))
                                    .color(if marked {
                                        accent_color(dark)
                                    } else {
                                        text_muted(dark)
                                    }),
                            )
                            .sense(egui::Sense::click()),
                        );
                        if resp.clicked() {
                            if marked {
                                self.bookmarks.remove(&n);
                            } else {
                                self.bookmarks.insert(n);
                            }
                        }
                    }
                });

                let mut layouter = |ui: &egui::Ui, string: &str, wrap_width: f32| {
                    let mut job = highlight_code(
                        string,
                        tlang,
                        dark,
                        font_sz,
                        show_ws,
                        &find_q,
                        find_cs,
                    );
                    job.wrap.max_width = if wrap_w_override { wrap_width } else { f32::INFINITY };
                    ui.fonts(|f| f.layout_job(job))
                };

                if self.editing {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.text)
                            .desired_width(if self.word_wrap { ui.available_width() } else { f32::INFINITY })
                            .lock_focus(true)
                            .layouter(&mut layouter),
                    );
                } else {
                    let mut display = self.text.as_str();
                    ui.add(
                        egui::TextEdit::multiline(&mut display)
                            .desired_width(if self.word_wrap { ui.available_width() } else { f32::INFINITY })
                            .layouter(&mut layouter),
                    );
                }
            });
        });

        // Bottom Document Status Footer
        ui.separator();
        ui.horizontal(|ui| {
            let eol_tag = if self.use_crlf { "Windows (CR LF)" } else { "Unix (LF)" };
            let enc_tag = if has_bom { "UTF-8 BOM" } else { "UTF-8" };
            ui.label(
                egui::RichText::new(format!(
                    "{}   |   {}   |   {}   |   Marcadores: {}",
                    tlang.label(),
                    eol_tag,
                    enc_tag,
                    self.bookmarks.len()
                ))
                .font(egui::FontId::monospace(10.5))
                .color(text_muted(dark)),
            );
        });
    }
}

fn notes_file_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("tsedit").join("notepad_notes.txt"))
}

fn line_of_offset(text: &str, offset: usize) -> usize {
    let clamped = offset.min(text.len());
    text[..clamped].bytes().filter(|&b| b == b'\n').count() + 1
}

fn find_match_ranges(text: &str, query: &str, case_sensitive: bool) -> Vec<(usize, usize)> {
    if query.is_empty() || text.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    if case_sensitive {
        let mut start = 0usize;
        while let Some(pos) = text[start..].find(query) {
            let s = start + pos;
            let e = s + query.len();
            out.push((s, e));
            start = e.max(s + 1);
        }
    } else {
        let low_text = text.to_ascii_lowercase();
        let low_q = query.to_ascii_lowercase();
        if low_text.len() == text.len() {
            let mut start = 0usize;
            while let Some(pos) = low_text[start..].find(&low_q) {
                let s = start + pos;
                let e = s + low_q.len();
                out.push((s, e));
                start = e.max(s + 1);
            }
        }
    }
    out
}

pub(crate) fn validate_vpk_text(text: &str, ext: &str) -> VpkValidationResult {
    if text.starts_with('\u{FEFF}') {
        return VpkValidationResult {
            ok: false,
            message_es: "Advertencia BOM UTF-8: algunos archivos Source (.nut/.cfg/.vmt) fallan con BOM".into(),
            message_en: "UTF-8 BOM warning: some Source files (.nut/.cfg/.vmt) fail with BOM".into(),
        };
    }

    let mut brace_depth = 0i32;
    let mut first_extra_close = None;
    for (line_idx, line) in text.lines().enumerate() {
        let mut in_quotes = false;
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            if !in_quotes && c == '/' && chars.peek() == Some(&'/') {
                break;
            }
            if c == '\\' && in_quotes {
                chars.next();
                continue;
            }
            if c == '"' {
                in_quotes = !in_quotes;
            } else if !in_quotes {
                if c == '{' {
                    brace_depth += 1;
                } else if c == '}' {
                    brace_depth -= 1;
                    if brace_depth < 0 && first_extra_close.is_none() {
                        first_extra_close = Some(line_idx + 1);
                    }
                }
            }
        }
        if in_quotes && !matches!(ext.to_ascii_lowercase().as_str(), ".txt" | ".md" | ".nut" | ".lua") {
            return VpkValidationResult {
                ok: false,
                message_es: format!("Comilla sin cerrar en línea {}", line_idx + 1),
                message_en: format!("Unclosed quote on line {}", line_idx + 1),
            };
        }
    }

    if let Some(ln) = first_extra_close {
        return VpkValidationResult {
            ok: false,
            message_es: format!("Llave '}}' de más en línea {ln}"),
            message_en: format!("Extra closing '}}' on line {ln}"),
        };
    }
    if brace_depth != 0 {
        return VpkValidationResult {
            ok: false,
            message_es: format!("Faltan {brace_depth} llave(s) de cierre '}}'"),
            message_en: format!("Missing {brace_depth} closing '}}' brace(s)"),
        };
    }
    VpkValidationResult {
        ok: true,
        message_es: "✓ Estructura VPK válida ({ } y \"\" balanceados)".into(),
        message_en: "✓ Valid VPK syntax (balanced { } & \"\")".into(),
    }
}

fn source_vpk_templates() -> &'static [(&'static str, &'static str)] {
    &[
        (
            "addoninfo.txt (L4D2)",
            "\"AddonInfo\"\n{\n\taddonSteamAppID\t\t550\n\taddontitle\t\t\"Mi Addon\"\n\taddonversion\t\t1.0\n\taddonauthor\t\t\"Autor\"\n\taddonDescription\t\"Descripción del addon.\"\n}\n",
        ),
        (
            "VMT VertexLitGeneric (Modelo 3D)",
            "\"VertexLitGeneric\"\n{\n\t\"$basetexture\"\t\"models/mi_ruta/textura\"\n\t\"$bumpmap\"\t\"models/mi_ruta/textura_normal\"\n\t\"$phong\"\t\t\"1\"\n\t\"$phongexponent\"\t\"15\"\n\t\"$phongboost\"\t\"1.2\"\n\t\"$nocull\"\t\"0\"\n}\n",
        ),
        (
            "VMT UnlitGeneric (HUD / Icono)",
            "\"UnlitGeneric\"\n{\n\t\"$basetexture\"\t\"vgui/hud/mi_icono\"\n\t\"$translucent\"\t\"1\"\n\t\"$vertexcolor\"\t\"1\"\n\t\"$vertexalpha\"\t\"1\"\n\t\"$ignorez\"\t\t\"1\"\n}\n",
        ),
        (
            "VMT LightmappedGeneric (Mapa)",
            "\"LightmappedGeneric\"\n{\n\t\"$basetexture\"\t\"custom/pared_01\"\n\t\"$surfaceprop\"\t\"concrete\"\n}\n",
        ),
        (
            "Squirrel VScript (.nut)",
            "// VScript compatible con VPK\nfunction OnGameEvent_round_start(params)\n{\n\tprintl(\"[TSedit VScript] Ronda iniciada\");\n}\n",
        ),
    ]
}

fn highlight_code(
    text: &str,
    lang: TextLang,
    dark: bool,
    font_sz: f32,
    show_ws: bool,
    find_q: &str,
    find_cs: bool,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let font = egui::FontId::monospace(font_sz);
    let normal_color = if dark { Color32::from_rgb(230, 234, 240) } else { Color32::from_rgb(26, 32, 44) };
    let comment_color = Color32::from_rgb(120, 146, 128);
    let string_color = if dark { Color32::from_rgb(232, 178, 102) } else { Color32::from_rgb(168, 86, 18) };
    let param_color = if dark { Color32::from_rgb(111, 189, 238) } else { Color32::from_rgb(28, 98, 210) };
    let kw_color = if dark { Color32::from_rgb(214, 142, 238) } else { Color32::from_rgb(142, 48, 182) };
    let brace_color = if dark { Color32::from_rgb(255, 206, 118) } else { Color32::from_rgb(190, 96, 12) };
    let num_color = if dark { Color32::from_rgb(168, 214, 134) } else { Color32::from_rgb(38, 132, 58) };
    let match_bg = if dark { Color32::from_rgb(98, 72, 24) } else { Color32::from_rgb(255, 230, 128) };

    let matches = if find_q.is_empty() {
        Vec::new()
    } else {
        find_match_ranges(text, find_q, find_cs)
    };

    let push_slice = |job: &mut egui::text::LayoutJob, s: &str, base_off: usize, color: Color32| {
        let mut fmt = egui::TextFormat::simple(font.clone(), color);
        if !matches.is_empty() {
            let end_off = base_off + s.len();
            if matches.iter().any(|&(ms, me)| base_off < me && end_off > ms) {
                fmt.background = match_bg;
            }
        }
        if show_ws && (s.contains(' ') || s.contains('\t')) {
            let vis = s.replace(' ', "·").replace('\t', "→   ");
            job.append(&vis, 0.0, fmt);
        } else {
            job.append(s, 0.0, fmt);
        }
    };

    let mut global_off = 0usize;
    for line in text.split_inclusive('\n') {
        let line_len = line.len();
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") || (lang == TextLang::Lua && trimmed.starts_with("--")) {
            push_slice(&mut job, line, global_off, comment_color);
            global_off += line_len;
            continue;
        }
        let mut chars = line.char_indices().peekable();
        while let Some((idx, ch)) = chars.next() {
            if ch == '/' && line[idx..].starts_with("//") {
                push_slice(&mut job, &line[idx..], global_off + idx, comment_color);
                break;
            } else if ch == '-' && lang == TextLang::Lua && line[idx..].starts_with("--") {
                push_slice(&mut job, &line[idx..], global_off + idx, comment_color);
                break;
            } else if ch == '"' || (matches!(lang, TextLang::Squirrel | TextLang::Lua) && ch == '\'') {
                let quote = ch;
                let mut end = idx + ch.len_utf8();
                let mut esc = false;
                while let Some((j, c2)) = chars.next() {
                    end = j + c2.len_utf8();
                    if esc {
                        esc = false;
                        continue;
                    }
                    if c2 == '\\' {
                        esc = true;
                        continue;
                    }
                    if c2 == quote {
                        break;
                    }
                }
                push_slice(&mut job, &line[idx..end], global_off + idx, string_color);
            } else if (lang == TextLang::KeyValues && (ch == '$' || ch == '#'))
                || (lang == TextLang::Structured && ch == '<')
            {
                let mut end = idx + ch.len_utf8();
                while let Some(&(j, c2)) = chars.peek() {
                    if c2.is_alphanumeric() || c2 == '_' || c2 == '-' || c2 == '/' {
                        end = j + c2.len_utf8();
                        chars.next();
                    } else {
                        break;
                    }
                }
                push_slice(&mut job, &line[idx..end], global_off + idx, param_color);
            } else if ch == '{' || ch == '}' || ch == '[' || ch == ']' {
                let end = idx + ch.len_utf8();
                push_slice(&mut job, &line[idx..end], global_off + idx, brace_color);
            } else if ch.is_ascii_digit() {
                let mut end = idx + 1;
                while let Some(&(j, c2)) = chars.peek() {
                    if c2.is_ascii_hexdigit() || c2 == '.' || c2 == 'x' || c2 == 'X' {
                        end = j + c2.len_utf8();
                        chars.next();
                    } else {
                        break;
                    }
                }
                push_slice(&mut job, &line[idx..end], global_off + idx, num_color);
            } else if (ch.is_ascii_alphabetic() || ch == '_') && matches!(lang, TextLang::Squirrel | TextLang::Lua | TextLang::Structured) {
                let mut end = idx + ch.len_utf8();
                while let Some(&(j, c2)) = chars.peek() {
                    if c2.is_ascii_alphanumeric() || c2 == '_' {
                        end = j + c2.len_utf8();
                        chars.next();
                    } else {
                        break;
                    }
                }
                let word = &line[idx..end];
                let is_kw = matches!(
                    word,
                    "local" | "function" | "return" | "if" | "else" | "for" | "foreach" | "while" | "do"
                        | "switch" | "case" | "default" | "break" | "continue" | "class" | "extends"
                        | "constructor" | "this" | "base" | "true" | "false" | "null" | "nil"
                        | "and" | "or" | "not" | "in" | "try" | "catch" | "throw" | "static" | "const" | "enum" | "then" | "end"
                );
                push_slice(
                    &mut job,
                    word,
                    global_off + idx,
                    if is_kw { kw_color } else { normal_color },
                );
            } else {
                let end = idx + ch.len_utf8();
                push_slice(&mut job, &line[idx..end], global_off + idx, normal_color);
            }
        }
        global_off += line_len;
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notepad_vpk_validator_checks_braces_quotes_and_bom() {
        let ok = validate_vpk_text("\"VertexLitGeneric\"\n{\n\t\"$basetexture\" \"models/a\"\n}\n", ".vmt");
        assert!(ok.ok);

        let unclosed = validate_vpk_text("\"VertexLitGeneric\"\n{\n\t\"$basetexture\" \"models/a\"\n", ".vmt");
        assert!(!unclosed.ok);

        let bom = validate_vpk_text("\u{FEFF}// script\n", ".nut");
        assert!(!bom.ok);
    }

    #[test]
    fn notepad_find_replace_and_eol_tools_work() {
        let mut tp = TextPreview::new();
        tp.set_text("hello world   \nhello\n".into(), ".txt".into(), false);
        tp.trim_trailing_whitespace();
        assert!(!tp.text.contains("   \r\n"));
        tp.find_query = "hello".into();
        tp.replace_query = "hola".into();
        assert_eq!(tp.replace_all_matches(), 2);
        assert!(tp.text.contains("hola world"));
        tp.convert_eol(false);
        assert!(!tp.text.contains("\r\n"));
    }
}
