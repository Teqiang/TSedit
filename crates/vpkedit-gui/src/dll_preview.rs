use crate::dir_preview::format_size;
use crate::i18n::tr;
use crate::options::AppLanguage;
use crate::theme::{
    accent_button, accent_color, border_color, cool_color, ruled_button,
    safe_side_panel_max_width, slite_bar, text_muted, text_primary, text_secondary, well_frame,
    HL_ACCENT_SOFT, HL_BAD, HL_HOVER, HL_OK, HL_PANEL, HL_WELL, LT_HOVER, LT_PANEL, LT_WELL,
};
use eframe::egui::{self, CornerRadius, Margin, Stroke};
use std::collections::BTreeMap;
use std::fmt::Write as _;

#[derive(Debug, Clone)]
pub struct PeSection {
    pub name: String,
    pub virtual_size: u32,
    pub virtual_address: u32,
    pub raw_size: u32,
    pub raw_ptr: u32,
    #[allow(dead_code)]
    pub characteristics: u32,
}

#[derive(Debug, Clone)]
pub struct PeExport {
    pub ordinal: u32,
    pub name: String,
    pub rva: u32,
    pub file_offset: Option<usize>,
    pub forwarder: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PeImportModule {
    pub dll_name: String,
    pub symbols: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ClrMethodInfo {
    pub name: String,
    pub rva: u32,
    pub file_offset: Option<usize>,
    #[allow(dead_code)]
    pub flags: u16,
    pub sig_text: String,
    pub il_lines: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ClrTypeInfo {
    pub namespace: String,
    pub name: String,
    pub flags: u32,
    pub fields: Vec<(String, u16)>,
    pub methods: Vec<ClrMethodInfo>,
}

#[derive(Debug, Clone)]
pub struct ClrMetadata {
    pub runtime_version: String,
    pub assembly_name: String,
    pub types: Vec<ClrTypeInfo>,
    pub assembly_refs: Vec<String>,
    pub user_strings: Vec<DllStringEntry>,
}

#[derive(Debug, Clone)]
pub struct DllStringEntry {
    pub offset: usize,
    pub max_bytes: usize,
    pub utf16: bool,
    pub value: String,
    pub origin: &'static str,
}

#[derive(Debug, Clone)]
pub struct PeAnalysis {
    pub is_pe: bool,
    pub is_64: bool,
    pub machine: String,
    pub subsystem: String,
    pub entry_rva: u32,
    pub image_base: u64,
    pub characteristics: u16,
    pub sections: Vec<PeSection>,
    pub exports: Vec<PeExport>,
    pub imports: Vec<PeImportModule>,
    pub clr: Option<ClrMetadata>,
    pub strings: Vec<DllStringEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TreeSelection {
    Overview,
    Exports,
    Imports,
    ClrAssembly,
    ClrType(usize),
    ClrMethod(usize, usize),
    Strings,
    HexEditor,
}

pub struct DllPreview {
    file_name: String,
    data: Vec<u8>,
    original_data: Vec<u8>,
    read_only: bool,
    analysis: PeAnalysis,
    selection: TreeSelection,
    search: String,
    hex_cursor: usize,
    hex_goto: String,
    hex_patch_bytes: String,
    editing_string_idx: Option<usize>,
    editing_string_buf: String,
    status_msg: Option<(bool, String)>,
    undo_stack: Vec<Vec<u8>>,
    pending_save: Option<Vec<u8>>,
}

impl DllPreview {
    pub fn new() -> Self {
        Self {
            file_name: String::new(),
            data: Vec::new(),
            original_data: Vec::new(),
            read_only: true,
            analysis: PeAnalysis::empty(),
            selection: TreeSelection::Overview,
            search: String::new(),
            hex_cursor: 0,
            hex_goto: String::new(),
            hex_patch_bytes: String::new(),
            editing_string_idx: None,
            editing_string_buf: String::new(),
            status_msg: None,
            undo_stack: Vec::new(),
            pending_save: None,
        }
    }

    pub fn load(&mut self, path_or_name: &str, bytes: Vec<u8>, read_only: bool) {
        self.file_name = path_or_name
            .rsplit('/')
            .next()
            .unwrap_or(path_or_name)
            .to_string();
        self.original_data = bytes.clone();
        self.data = bytes;
        self.read_only = read_only;
        self.analysis = parse_pe_dll(&self.data);
        self.selection = if self.analysis.clr.is_some() {
            TreeSelection::ClrAssembly
        } else {
            TreeSelection::Overview
        };
        self.search.clear();
        self.hex_cursor = 0;
        self.hex_goto.clear();
        self.hex_patch_bytes.clear();
        self.editing_string_idx = None;
        self.editing_string_buf.clear();
        self.status_msg = None;
        self.undo_stack.clear();
        self.pending_save = None;
    }

    pub fn is_dirty(&self) -> bool {
        !self.read_only && (self.pending_save.is_some() || self.data != self.original_data)
    }

    pub fn commit_pending_bytes(&mut self) -> Option<Vec<u8>> {
        if let Some(b) = self.pending_save.take() {
            return Some(b);
        }
        if !self.read_only && self.data != self.original_data {
            self.original_data = self.data.clone();
            return Some(self.data.clone());
        }
        None
    }

    pub fn take_save(&mut self) -> Option<Vec<u8>> {
        self.pending_save.take()
    }

    fn apply_patch(&mut self, new_bytes: Vec<u8>, msg: String) {
        if self.undo_stack.len() >= 32 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.data.clone());
        self.data = new_bytes;
        self.analysis = parse_pe_dll(&self.data);
        self.status_msg = Some((true, msg));
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, lang: AppLanguage, icons: &crate::icons::IconAtlas, entry_path: &str) {
        let es = lang.resolve() == AppLanguage::Spanish;
        let dark = ui.visuals().dark_mode;
        let s = tr(lang);
        let modified = self.data != self.original_data;

        if self.data.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new(if es { "DLL vacía." } else { "Empty DLL." }).color(text_muted(dark)));
            });
            return;
        }

        let badge_path = if entry_path.is_empty() { self.file_name.as_str() } else { entry_path };
        let badge_name = badge_path.rsplit('/').next().unwrap_or(badge_path);
        slite_bar(ui, "dll_slite_toolbar", dark, Some((icons, badge_path, false, badge_name)), |ui| {
            let badge = if self.analysis.clr.is_some() {
                "TSedit · .NET CLR + PE"
            } else if self.analysis.is_pe {
                if self.analysis.is_64 { "TSedit · PE32+ x64" } else { "TSedit · PE32 x86" }
            } else {
                "Binary"
            };
            ui.label(egui::RichText::new(&self.file_name).strong().size(14.0).color(text_primary(dark)));
            ui.label(egui::RichText::new(badge).monospace().size(11.5).color(cool_color(dark)));
            ui.label(egui::RichText::new(format_size(self.data.len() as u64)).monospace().size(11.5).color(text_muted(dark)));

            ui.separator();
            if !self.read_only {
                if ui.add_enabled(modified, accent_button(if es { "Aplicar" } else { "Apply" })).clicked() {
                    self.pending_save = Some(self.data.clone());
                    self.original_data = self.data.clone();
                    self.status_msg = Some((true, if es { "DLL guardada en el paquete VPK." } else { "DLL saved to VPK archive." }.into()));
                }
                if ui.add_enabled(!self.undo_stack.is_empty(), ruled_button(if es { "Deshacer parche" } else { "Undo Patch" }, dark)).clicked() {
                    if let Some(prev) = self.undo_stack.pop() {
                        self.data = prev;
                        self.analysis = parse_pe_dll(&self.data);
                        self.status_msg = None;
                    }
                }
                if modified && ui.add(ruled_button(if es { "Restaurar" } else { "Revert" }, dark)).clicked() {
                    self.data = self.original_data.clone();
                    self.undo_stack.clear();
                    self.analysis = parse_pe_dll(&self.data);
                    self.status_msg = None;
                }
            } else {
                ui.label(egui::RichText::new(s.text_read_only).size(11.5).color(text_muted(dark)));
            }

            if ui.add(ruled_button(if es { "Exportar .DLL..." } else { "Export .DLL..." }, dark)).clicked() {
                if let Some(dest) = rfd::FileDialog::new()
                    .add_filter("Library / Executable", &["dll", "exe"])
                    .set_file_name(&self.file_name)
                    .save_file()
                {
                    let _ = std::fs::write(dest, &self.data);
                }
            }

            if let Some((ok, ref msg)) = self.status_msg {
                ui.separator();
                ui.colored_label(if ok { HL_OK } else { HL_BAD }, msg);
            }
        });
        ui.add_space(4.0);

        // Left dnSpy Assembly & PE Explorer Tree
        egui::SidePanel::left("dnspy_tree_panel")
            .resizable(true)
            .default_width(270.0)
            .min_width(210.0)
            .max_width(safe_side_panel_max_width(ui.ctx(), 210.0, 0.38, 460.0))
            .frame(
                egui::Frame::NONE
                    .fill(if dark { HL_PANEL } else { LT_PANEL })
                    .inner_margin(Margin::same(8))
                    .stroke(Stroke::new(1.0_f32, border_color(dark)))
                    .corner_radius(CornerRadius::same(6)),
            )
            .show_inside(ui, |ui| {
                ui.label(egui::RichText::new(if es { "Explorador de Ensamblado" } else { "Assembly Explorer" }).strong().size(12.5).color(accent_color(dark)));
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text(if es { "Filtrar clases, métodos, exports..." } else { "Filter types, methods, exports..." })
                        .desired_width(f32::INFINITY),
                );
                ui.separator();

                let q = self.search.trim().to_ascii_lowercase();
                egui::ScrollArea::vertical().id_salt("dnspy_tree_scroll").auto_shrink([false, false]).show(ui, |ui| {
                    let mut row_btn = |ui: &mut egui::Ui, label: &str, sel: TreeSelection| {
                        let active = self.selection == sel;
                        let resp = ui.selectable_label(active, egui::RichText::new(label).size(12.0));
                        if resp.clicked() {
                            self.selection = sel;
                        }
                    };

                    row_btn(ui, if es { "📋 Resumen PE & Secciones" } else { "📋 PE Header & Sections" }, TreeSelection::Overview);
                    row_btn(
                        ui,
                        &format!("📤 {} ({})", if es { "Exportaciones" } else { "Exports" }, self.analysis.exports.len()),
                        TreeSelection::Exports,
                    );
                    row_btn(
                        ui,
                        &format!("📥 {} ({} DLLs)", if es { "Importaciones" } else { "Imports" }, self.analysis.imports.len()),
                        TreeSelection::Imports,
                    );
                    row_btn(
                        ui,
                        &format!("🔤 {} ({})", if es { "Cadenas / Parches" } else { "Strings / Patch" }, self.analysis.strings.len()),
                        TreeSelection::Strings,
                    );
                    row_btn(ui, if es { "🧱 Editor Hex / IL Bytes" } else { "🧱 Hex / Byte Patcher" }, TreeSelection::HexEditor);

                    if let Some(clr) = self.analysis.clr.clone() {
                        ui.separator();
                        row_btn(
                            ui,
                            &format!("📦 {} ({})", if clr.assembly_name.is_empty() { ".NET Assembly" } else { &clr.assembly_name }, clr.types.len()),
                            TreeSelection::ClrAssembly,
                        );

                        // Group types by namespace just like dnSpy
                        let mut by_ns: BTreeMap<String, Vec<usize>> = BTreeMap::new();
                        for (ti, t) in clr.types.iter().enumerate() {
                            if !q.is_empty()
                                && !t.name.to_ascii_lowercase().contains(&q)
                                && !t.namespace.to_ascii_lowercase().contains(&q)
                                && !t.methods.iter().any(|m| m.name.to_ascii_lowercase().contains(&q))
                            {
                                continue;
                            }
                            let ns = if t.namespace.is_empty() { "<Global>".to_string() } else { t.namespace.clone() };
                            by_ns.entry(ns).or_default().push(ti);
                        }

                        for (ns, type_indices) in by_ns {
                            egui::CollapsingHeader::new(egui::RichText::new(format!("{{}} {ns}")).size(11.5).color(cool_color(dark)))
                                .id_salt(("clr_ns", &ns))
                                .default_open(!q.is_empty())
                                .show(ui, |ui| {
                                    for ti in type_indices {
                                        let t = &clr.types[ti];
                                        let active_t = self.selection == TreeSelection::ClrType(ti);
                                        let hdr = egui::CollapsingHeader::new(
                                            egui::RichText::new(format!("C {}", t.name))
                                                .size(11.5)
                                                .color(if active_t { accent_color(dark) } else { text_primary(dark) }),
                                        )
                                        .id_salt(("clr_t", ti))
                                        .default_open(!q.is_empty());
                                        let hr = hdr.show(ui, |ui| {
                                            for (mi, m) in t.methods.iter().enumerate() {
                                                let active_m = self.selection == TreeSelection::ClrMethod(ti, mi);
                                                if ui.selectable_label(active_m, egui::RichText::new(format!("  ƒ {}()", m.name)).monospace().size(11.0)).clicked() {
                                                    self.selection = TreeSelection::ClrMethod(ti, mi);
                                                }
                                            }
                                            for (fname, _) in &t.fields {
                                                ui.label(egui::RichText::new(format!("  🔹 {fname}")).monospace().size(10.5).color(text_muted(dark)));
                                            }
                                        });
                                        if hr.header_response.clicked() {
                                            self.selection = TreeSelection::ClrType(ti);
                                        }
                                    }
                                });
                        }
                    }
                });
            });

        // Right Main Decompiler / PE / Editor Stage
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(if dark { HL_WELL } else { LT_WELL })
                    .inner_margin(Margin::same(10))
                    .corner_radius(CornerRadius::same(6)),
            )
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("dnspy_main_scroll").auto_shrink([false, false]).show(ui, |ui| {
                    let q = self.search.trim().to_ascii_lowercase();
                    match self.selection.clone() {
                        TreeSelection::Overview => self.render_overview(ui, es, dark),
                        TreeSelection::Exports => self.render_exports(ui, &q, es, dark),
                        TreeSelection::Imports => self.render_imports(ui, &q, es, dark),
                        TreeSelection::ClrAssembly => self.render_clr_assembly(ui, es, dark),
                        TreeSelection::ClrType(ti) => self.render_clr_type(ui, ti, es, dark),
                        TreeSelection::ClrMethod(ti, mi) => self.render_clr_method(ui, ti, mi, es, dark),
                        TreeSelection::Strings => self.render_strings_editor(ui, &q, es, dark),
                        TreeSelection::HexEditor => self.render_hex_editor(ui, es, dark),
                    }
                });
            });
    }

    fn render_overview(&self, ui: &mut egui::Ui, es: bool, dark: bool) {
        if !self.analysis.is_pe {
            ui.label(egui::RichText::new(if es { "Este archivo no tiene cabecera PE válida; usa el Editor Hex." } else { "Not a valid PE binary; use the Hex Editor." }).color(HL_BAD));
            return;
        }
        well_frame(dark).inner_margin(Margin::same(12)).show(ui, |ui| {
            ui.label(egui::RichText::new(if es { "Cabecera Portable Executable (PE)" } else { "Portable Executable Header" }).strong().size(14.0).color(accent_color(dark)));
            ui.add_space(6.0);
            egui::Grid::new("dll_pe_grid").num_columns(2).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
                let mut row = |k: &str, v: String| {
                    ui.label(egui::RichText::new(k).strong().color(text_secondary(dark)));
                    ui.label(egui::RichText::new(v).monospace().color(text_primary(dark)));
                    ui.end_row();
                };
                row(if es { "Arquitectura:" } else { "Architecture:" }, self.analysis.machine.clone());
                row(if es { "Subsistema:" } else { "Subsystem:" }, self.analysis.subsystem.clone());
                row("ImageBase:", format!("0x{:016X}", self.analysis.image_base));
                row("EntryPoint RVA:", format!("0x{:08X}", self.analysis.entry_rva));
                row("Characteristics:", format!("0x{:04X}", self.analysis.characteristics));
                row(if es { "Secciones:" } else { "Sections:" }, format!("{}", self.analysis.sections.len()));
                row(if es { "Exportaciones:" } else { "Exports:" }, format!("{}", self.analysis.exports.len()));
                row(if es { "Módulos importados:" } else { "Imported DLLs:" }, format!("{}", self.analysis.imports.len()));
                if let Some(ref clr) = self.analysis.clr {
                    row(".NET Runtime:", clr.runtime_version.clone());
                    row(".NET Types:", format!("{}", clr.types.len()));
                }
            });
        });

        ui.add_space(8.0);
        well_frame(dark).inner_margin(Margin::same(12)).show(ui, |ui| {
            ui.label(egui::RichText::new(if es { "Tabla de Secciones PE" } else { "PE Sections" }).strong().size(13.0).color(cool_color(dark)));
            ui.add_space(6.0);
            egui::Grid::new("dll_sec_grid").num_columns(5).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
                for h in ["Nombre", "VirtualAddr", "VirtualSize", "RawPtr", "RawSize"] {
                    ui.label(egui::RichText::new(h).strong().size(11.5).color(text_muted(dark)));
                }
                ui.end_row();
                for sec in &self.analysis.sections {
                    ui.label(egui::RichText::new(&sec.name).monospace().color(accent_color(dark)));
                    ui.label(egui::RichText::new(format!("0x{:08X}", sec.virtual_address)).monospace());
                    ui.label(egui::RichText::new(format!("0x{:X}", sec.virtual_size)).monospace());
                    ui.label(egui::RichText::new(format!("0x{:08X}", sec.raw_ptr)).monospace());
                    ui.label(egui::RichText::new(format!("0x{:X} ({})", sec.raw_size, format_size(sec.raw_size as u64))).monospace());
                    ui.end_row();
                }
            });
        });
    }

    fn render_exports(&mut self, ui: &mut egui::Ui, q: &str, es: bool, dark: bool) {
        ui.label(egui::RichText::new(format!("{} ({})", if es { "Funciones Exportadas" } else { "Exported Functions" }, self.analysis.exports.len())).strong().size(14.0).color(accent_color(dark)));
        ui.add_space(6.0);
        if self.analysis.exports.is_empty() {
            ui.label(egui::RichText::new(if es { "Sin tabla de exportación." } else { "No export table found." }).color(text_muted(dark)));
            return;
        }
        let mut jump_hex = None;
        egui::Grid::new("dll_exp_grid").num_columns(4).spacing([12.0, 4.0]).striped(true).show(ui, |ui| {
            for h in ["Ord", if es { "Símbolo" } else { "Symbol" }, "RVA", "File Offset"] {
                ui.label(egui::RichText::new(h).strong().size(11.5).color(text_muted(dark)));
            }
            ui.end_row();
            for ex in self.analysis.exports.iter().take(2000) {
                if !q.is_empty() && !ex.name.to_ascii_lowercase().contains(q) {
                    continue;
                }
                ui.label(egui::RichText::new(format!("{}", ex.ordinal)).monospace().color(text_muted(dark)));
                let sym_txt = if let Some(ref fwd) = ex.forwarder {
                    format!("{} -> {}", ex.name, fwd)
                } else {
                    ex.name.clone()
                };
                ui.label(egui::RichText::new(sym_txt).monospace().color(text_primary(dark)));
                ui.label(egui::RichText::new(format!("0x{:08X}", ex.rva)).monospace().color(cool_color(dark)));
                if let Some(off) = ex.file_offset {
                    if ui.link(format!("0x{off:08X}")).clicked() {
                        jump_hex = Some(off);
                    }
                } else {
                    ui.label("-");
                }
                ui.end_row();
            }
        });
        if let Some(off) = jump_hex {
            self.hex_cursor = off;
            self.selection = TreeSelection::HexEditor;
        }
    }

    fn render_imports(&self, ui: &mut egui::Ui, q: &str, es: bool, dark: bool) {
        ui.label(egui::RichText::new(format!("{} ({} DLLs)", if es { "Dependencias e Importaciones" } else { "Imported Modules" }, self.analysis.imports.len())).strong().size(14.0).color(accent_color(dark)));
        ui.add_space(6.0);
        for imp in &self.analysis.imports {
            let matching: Vec<&String> = imp
                .symbols
                .iter()
                .filter(|s| q.is_empty() || s.to_ascii_lowercase().contains(q) || imp.dll_name.to_ascii_lowercase().contains(q))
                .collect();
            if !q.is_empty() && matching.is_empty() {
                continue;
            }
            egui::CollapsingHeader::new(
                egui::RichText::new(format!("{} ({})", imp.dll_name, imp.symbols.len()))
                    .strong()
                    .color(cool_color(dark)),
            )
            .default_open(!q.is_empty())
            .show(ui, |ui| {
                for sym in matching.into_iter().take(400) {
                    ui.label(egui::RichText::new(format!("  • {sym}")).monospace().size(11.5).color(text_primary(dark)));
                }
            });
        }
    }

    fn render_clr_assembly(&self, ui: &mut egui::Ui, es: bool, dark: bool) {
        let Some(ref clr) = self.analysis.clr else { return };
        well_frame(dark).inner_margin(Margin::same(12)).show(ui, |ui| {
            ui.label(egui::RichText::new("TSedit · .NET Assembly Metadata").strong().size(14.0).color(accent_color(dark)));
            ui.add_space(6.0);
            ui.label(format!("Assembly: {}", clr.assembly_name));
            ui.label(format!("CLR Runtime: {}", clr.runtime_version));
            ui.label(format!("Types: {}  |  UserStrings (#US): {}", clr.types.len(), clr.user_strings.len()));
            if !clr.assembly_refs.is_empty() {
                ui.separator();
                ui.label(egui::RichText::new(if es { "Referencias (.NET):" } else { "Assembly References:" }).strong().color(cool_color(dark)));
                for r in &clr.assembly_refs {
                    ui.label(egui::RichText::new(format!("  • {r}")).monospace().size(11.5));
                }
            }
        });
    }

    fn render_clr_type(&mut self, ui: &mut egui::Ui, ti: usize, es: bool, dark: bool) {
        let Some(clr) = self.analysis.clr.clone() else { return };
        let Some(t) = clr.types.get(ti) else { return };

        let mut code = String::new();
        if !t.namespace.is_empty() {
            let _ = writeln!(code, "namespace {}\n{{", t.namespace);
        }
        let vis = if (t.flags & 0x7) == 1 || (t.flags & 0x7) == 2 { "public " } else { "internal " };
        let _ = writeln!(code, "    {vis}class {}", t.name);
        let _ = writeln!(code, "    {{");
        for (fname, fflags) in &t.fields {
            let fv = if (*fflags & 0x7) == 6 { "public" } else { "private" };
            let _ = writeln!(code, "        {fv} field {fname};");
        }
        if !t.fields.is_empty() && !t.methods.is_empty() {
            let _ = writeln!(code);
        }
        for m in &t.methods {
            let _ = writeln!(code, "        // RVA: 0x{:08X} | IL lines: {}", m.rva, m.il_lines.len());
            let _ = writeln!(code, "        {} {{ ... }}", m.sig_text);
        }
        let _ = writeln!(code, "    }}");
        if !t.namespace.is_empty() {
            let _ = writeln!(code, "}}");
        }

        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("{}.{}", t.namespace, t.name)).strong().size(14.0).color(accent_color(dark)));
            if ui.add(ruled_button(if es { "Copiar código" } else { "Copy C# view" }, dark)).clicked() {
                ui.ctx().copy_text(code.clone());
            }
        });
        ui.add_space(6.0);
        well_frame(dark).inner_margin(Margin::same(10)).show(ui, |ui| {
            let mut disp = code.as_str();
            ui.add(
                egui::TextEdit::multiline(&mut disp)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY),
            );
        });
        ui.add_space(6.0);
        for (mi, m) in t.methods.iter().enumerate() {
            if ui.link(format!("Inspect MSIL -> {}()", m.name)).clicked() {
                self.selection = TreeSelection::ClrMethod(ti, mi);
            }
        }
    }

    fn render_clr_method(&mut self, ui: &mut egui::Ui, ti: usize, mi: usize, es: bool, dark: bool) {
        let Some(clr) = self.analysis.clr.clone() else { return };
        let Some(t) = clr.types.get(ti) else { return };
        let Some(m) = t.methods.get(mi) else { return };

        let mut text = format!("// {}.{} (TSedit MSIL Disassembly)\n// RVA: 0x{:08X}\n{}\n{{\n", t.namespace, t.name, m.rva, m.sig_text);
        if m.il_lines.is_empty() {
            text.push_str("    // (Sin cuerpo IL o método externo / abstracto)\n");
        } else {
            for line in &m.il_lines {
                text.push_str("    ");
                text.push_str(line);
                text.push('\n');
            }
        }
        text.push_str("}\n");

        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("ƒ {}::{}", t.name, m.name)).strong().size(14.0).color(accent_color(dark)));
            if let Some(off) = m.file_offset {
                if ui.add(ruled_button(if es { "Editar bytes IL en Hex" } else { "Patch IL in Hex" }, dark)).clicked() {
                    self.hex_cursor = off;
                    self.selection = TreeSelection::HexEditor;
                }
            }
            if ui.add(ruled_button(if es { "Copiar IL" } else { "Copy IL" }, dark)).clicked() {
                ui.ctx().copy_text(text.clone());
            }
        });
        ui.add_space(6.0);
        well_frame(dark).inner_margin(Margin::same(10)).show(ui, |ui| {
            let mut disp = text.as_str();
            ui.add(
                egui::TextEdit::multiline(&mut disp)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY),
            );
        });
    }

    fn render_strings_editor(&mut self, ui: &mut egui::Ui, q: &str, es: bool, dark: bool) {
        ui.label(
            egui::RichText::new(if es {
                "Cadenas en la DLL (clic en Parchear para editar texto de forma segura)"
            } else {
                "DLL Strings (click Patch to edit string bytes safely in-place)"
            })
            .strong()
            .size(13.5)
            .color(accent_color(dark)),
        );
        ui.add_space(6.0);

        let entries = self.analysis.strings.clone();
        let mut commit_patch: Option<(usize, usize, bool, String)> = None;
        let mut jump_hex: Option<usize> = None;

        for (idx, st) in entries.iter().enumerate().take(1200) {
            if !q.is_empty() && !st.value.to_ascii_lowercase().contains(q) && !st.origin.to_ascii_lowercase().contains(q) {
                continue;
            }
            let editing_this = self.editing_string_idx == Some(idx);
            ui.horizontal(|ui| {
                if ui.link(format!("0x{:06X}", st.offset)).clicked() {
                    jump_hex = Some(st.offset);
                }
                ui.label(egui::RichText::new(st.origin).monospace().size(10.5).color(cool_color(dark)));
                if editing_this {
                    ui.add(egui::TextEdit::singleline(&mut self.editing_string_buf).desired_width(240.0));
                    if ui.add(accent_button(if es { "Aplicar" } else { "Apply" })).clicked() {
                        commit_patch = Some((st.offset, st.max_bytes, st.utf16, self.editing_string_buf.clone()));
                        self.editing_string_idx = None;
                    }
                    if ui.add(ruled_button("×", dark)).clicked() {
                        self.editing_string_idx = None;
                    }
                } else {
                    ui.label(egui::RichText::new(&st.value).monospace().size(11.5).color(text_primary(dark)));
                    if !self.read_only && st.max_bytes > 0 {
                        if ui.add(ruled_button(if es { "Parchear" } else { "Patch" }, dark)).clicked() {
                            self.editing_string_idx = Some(idx);
                            self.editing_string_buf = st.value.clone();
                        }
                    }
                }
            });
        }

        if let Some(off) = jump_hex {
            self.hex_cursor = off;
            self.selection = TreeSelection::HexEditor;
        }
        if let Some((off, max_bytes, utf16, new_txt)) = commit_patch {
            let mut patched = self.data.clone();
            if write_in_place_string(&mut patched, off, max_bytes, utf16, &new_txt) {
                self.apply_patch(
                    patched,
                    if es {
                        format!("Cadena parcheada en 0x{off:06X}")
                    } else {
                        format!("Patched string at 0x{off:06X}")
                    },
                );
            } else {
                self.status_msg = Some((
                    false,
                    if es {
                        format!("El texto supera el espacio reservado ({max_bytes} bytes).")
                    } else {
                        format!("Text exceeds allocated slot ({max_bytes} bytes).")
                    },
                ));
            }
        }
    }

    fn render_hex_editor(&mut self, ui: &mut egui::Ui, es: bool, dark: bool) {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Offset:").size(12.0));
            ui.add(egui::TextEdit::singleline(&mut self.hex_goto).hint_text("0x1000").desired_width(90.0));
            if ui.add(ruled_button(if es { "Ir" } else { "Go" }, dark)).clicked() {
                let s = self.hex_goto.trim().trim_start_matches("0x").trim_start_matches("0X");
                if let Ok(v) = usize::from_str_radix(s, 16) {
                    self.hex_cursor = v.min(self.data.len().saturating_sub(1));
                }
            }
            if !self.read_only {
                ui.separator();
                ui.label(egui::RichText::new(if es { "Escribir bytes Hex:" } else { "Write Hex bytes:" }).size(12.0));
                ui.add(egui::TextEdit::singleline(&mut self.hex_patch_bytes).hint_text("90 90 C3").desired_width(140.0));
                if ui.add(accent_button(if es { "Parchear" } else { "Patch" })).clicked() {
                    if let Some(bytes) = parse_hex_bytes(&self.hex_patch_bytes) {
                        if !bytes.is_empty() && self.hex_cursor + bytes.len() <= self.data.len() {
                            let mut patched = self.data.clone();
                            patched[self.hex_cursor..self.hex_cursor + bytes.len()].copy_from_slice(&bytes);
                            self.apply_patch(
                                patched,
                                format!("{} {} bytes @ 0x{:06X}", if es { "Parcheados" } else { "Patched" }, bytes.len(), self.hex_cursor),
                            );
                        }
                    } else {
                        self.status_msg = Some((false, if es { "Hex inválido (ej: 90 C3)." } else { "Invalid hex bytes." }.into()));
                    }
                }
            }
        });
        ui.add_space(6.0);

        let total_rows = self.data.len().div_ceil(16);
        let start_row = (self.hex_cursor / 16).saturating_sub(4);
        let end_row = (start_row + 48).min(total_rows);
        well_frame(dark).inner_margin(Margin::same(8)).show(ui, |ui| {
            for r in start_row..end_row {
                let off = r * 16;
                let end = (off + 16).min(self.data.len());
                let slice = &self.data[off..end];
                let mut hex_str = String::with_capacity(48);
                let mut asc_str = String::with_capacity(16);
                for i in 0..16 {
                    if i < slice.len() {
                        let b = slice[i];
                        let _ = write!(hex_str, "{b:02X} ");
                        asc_str.push(if b.is_ascii_graphic() || b == b' ' { b as char } else { '.' });
                    } else {
                        hex_str.push_str("   ");
                    }
                }
                let selected_row = (self.hex_cursor / 16) == r;
                let row_txt = format!("{off:08X}  {hex_str} |{asc_str}|");
                let lbl = egui::RichText::new(row_txt)
                    .monospace()
                    .size(12.0)
                    .color(if selected_row { accent_color(dark) } else { text_primary(dark) });
                if ui.selectable_label(selected_row, lbl).clicked() {
                    self.hex_cursor = off;
                }
            }
        });
        let _ = (HL_ACCENT_SOFT, HL_HOVER, LT_HOVER);
    }
}

impl PeAnalysis {
    fn empty() -> Self {
        Self {
            is_pe: false,
            is_64: false,
            machine: String::new(),
            subsystem: String::new(),
            entry_rva: 0,
            image_base: 0,
            characteristics: 0,
            sections: Vec::new(),
            exports: Vec::new(),
            imports: Vec::new(),
            clr: None,
            strings: Vec::new(),
        }
    }
}

fn r16(b: &[u8], off: usize) -> Option<u16> {
    b.get(off..off + 2).map(|s| u16::from_le_bytes([s[0], s[1]]))
}
fn r32(b: &[u8], off: usize) -> Option<u32> {
    b.get(off..off + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}
fn r64(b: &[u8], off: usize) -> Option<u64> {
    b.get(off..off + 8).map(|s| u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
}

fn rva_to_off(sections: &[PeSection], rva: u32) -> Option<usize> {
    for s in sections {
        let span = s.virtual_size.max(s.raw_size);
        if rva >= s.virtual_address && rva < s.virtual_address.saturating_add(span) {
            let delta = rva - s.virtual_address;
            if delta < s.raw_size {
                return Some((s.raw_ptr + delta) as usize);
            }
        }
    }
    None
}

fn read_cstr(b: &[u8], off: usize) -> String {
    if off >= b.len() {
        return String::new();
    }
    let end = b[off..].iter().position(|&c| c == 0).unwrap_or(b.len() - off);
    String::from_utf8_lossy(&b[off..off + end]).into_owned()
}

pub(crate) fn parse_pe_dll(data: &[u8]) -> PeAnalysis {
    let mut out = PeAnalysis::empty();
    if data.len() < 0x40 || &data[0..2] != b"MZ" {
        out.strings = extract_dll_strings(data, 600);
        return out;
    }
    let Some(pe_off_u32) = r32(data, 0x3C) else {
        return out;
    };
    let pe_off = pe_off_u32 as usize;
    if data.get(pe_off..pe_off + 4) != Some(b"PE\0\0") {
        out.strings = extract_dll_strings(data, 600);
        return out;
    }
    out.is_pe = true;
    let coff = pe_off + 4;
    let machine_u16 = r16(data, coff).unwrap_or(0);
    out.machine = match machine_u16 {
        0x014C => "x86 (i386)".into(),
        0x8664 => "x64 (AMD64)".into(),
        0xAA64 => "ARM64".into(),
        other => format!("0x{other:04X}"),
    };
    let num_sections = r16(data, coff + 2).unwrap_or(0) as usize;
    let opt_size = r16(data, coff + 16).unwrap_or(0) as usize;
    out.characteristics = r16(data, coff + 18).unwrap_or(0);

    let opt = coff + 20;
    let magic = r16(data, opt).unwrap_or(0);
    out.is_64 = magic == 0x020B;
    out.entry_rva = r32(data, opt + 16).unwrap_or(0);
    out.image_base = if out.is_64 {
        r64(data, opt + 24).unwrap_or(0)
    } else {
        r32(data, opt + 28).unwrap_or(0) as u64
    };
    let sub_u16 = r16(data, opt + 68).unwrap_or(0);
    out.subsystem = match sub_u16 {
        1 => "Native".into(),
        2 => "Windows GUI".into(),
        3 => "Windows CUI".into(),
        _ => format!("Subsystem {sub_u16}"),
    };

    let dd_start = opt + if out.is_64 { 112 } else { 96 };
    let sec_table = opt + opt_size;
    for i in 0..num_sections.min(96) {
        let s_off = sec_table + i * 40;
        if s_off + 40 > data.len() {
            break;
        }
        let raw_name = &data[s_off..s_off + 8];
        let name = String::from_utf8_lossy(raw_name)
            .trim_end_matches('\0')
            .to_string();
        out.sections.push(PeSection {
            name,
            virtual_size: r32(data, s_off + 8).unwrap_or(0),
            virtual_address: r32(data, s_off + 12).unwrap_or(0),
            raw_size: r32(data, s_off + 16).unwrap_or(0),
            raw_ptr: r32(data, s_off + 20).unwrap_or(0),
            characteristics: r32(data, s_off + 36).unwrap_or(0),
        });
    }

    // Export Directory (DataDir 0)
    let exp_rva = r32(data, dd_start).unwrap_or(0);
    let exp_size = r32(data, dd_start + 4).unwrap_or(0);
    if exp_rva != 0 {
        if let Some(eo) = rva_to_off(&out.sections, exp_rva) {
            let ord_base = r32(data, eo + 16).unwrap_or(1);
            let num_funcs = r32(data, eo + 20).unwrap_or(0).min(8192) as usize;
            let num_names = r32(data, eo + 24).unwrap_or(0).min(8192) as usize;
            let funcs_rva = r32(data, eo + 28).unwrap_or(0);
            let names_rva = r32(data, eo + 32).unwrap_or(0);
            let ords_rva = r32(data, eo + 36).unwrap_or(0);

            let mut named_by_idx: BTreeMap<usize, String> = BTreeMap::new();
            if let (Some(no), Some(oo)) = (rva_to_off(&out.sections, names_rva), rva_to_off(&out.sections, ords_rva)) {
                for i in 0..num_names {
                    let nrva = r32(data, no + i * 4).unwrap_or(0);
                    let fidx = r16(data, oo + i * 2).unwrap_or(0) as usize;
                    if let Some(noff) = rva_to_off(&out.sections, nrva) {
                        named_by_idx.insert(fidx, read_cstr(data, noff));
                    }
                }
            }
            if let Some(fo) = rva_to_off(&out.sections, funcs_rva) {
                for i in 0..num_funcs {
                    let fn_rva = r32(data, fo + i * 4).unwrap_or(0);
                    if fn_rva == 0 {
                        continue;
                    }
                    let forwarder = if fn_rva >= exp_rva && fn_rva < exp_rva.saturating_add(exp_size) {
                        rva_to_off(&out.sections, fn_rva).map(|off| read_cstr(data, off))
                    } else {
                        None
                    };
                    out.exports.push(PeExport {
                        ordinal: ord_base + i as u32,
                        name: named_by_idx
                            .get(&i)
                            .cloned()
                            .unwrap_or_else(|| format!("Ordinal_{}", ord_base + i as u32)),
                        rva: fn_rva,
                        file_offset: rva_to_off(&out.sections, fn_rva),
                        forwarder,
                    });
                }
            }
        }
    }

    // Import Directory (DataDir 1)
    let imp_rva = r32(data, dd_start + 8).unwrap_or(0);
    if imp_rva != 0 {
        if let Some(mut io) = rva_to_off(&out.sections, imp_rva) {
            for _ in 0..256 {
                let ilt_rva = r32(data, io).unwrap_or(0);
                let name_rva = r32(data, io + 12).unwrap_or(0);
                let iat_rva = r32(data, io + 16).unwrap_or(0);
                if name_rva == 0 {
                    break;
                }
                let dll_name = rva_to_off(&out.sections, name_rva)
                    .map(|o| read_cstr(data, o))
                    .unwrap_or_default();
                let mut symbols = Vec::new();
                let thunk_rva = if ilt_rva != 0 { ilt_rva } else { iat_rva };
                if let Some(to) = rva_to_off(&out.sections, thunk_rva) {
                    let stride = if out.is_64 { 8 } else { 4 };
                    for j in 0..1024 {
                        let entry_off = to + j * stride;
                        let val = if out.is_64 {
                            r64(data, entry_off).unwrap_or(0)
                        } else {
                            r32(data, entry_off).unwrap_or(0) as u64
                        };
                        if val == 0 {
                            break;
                        }
                        let is_ord = if out.is_64 {
                            (val & (1u64 << 63)) != 0
                        } else {
                            (val & (1u64 << 31)) != 0
                        };
                        if is_ord {
                            symbols.push(format!("Ordinal #{}", val & 0xFFFF));
                        } else if let Some(hint_off) = rva_to_off(&out.sections, val as u32) {
                            symbols.push(read_cstr(data, hint_off + 2));
                        }
                    }
                }
                out.imports.push(PeImportModule { dll_name, symbols });
                io += 20;
            }
        }
    }

    // CLR Runtime Header (DataDir 14) -> dnSpy .NET Assembly Decompiler
    let clr_rva = r32(data, dd_start + 14 * 8).unwrap_or(0);
    if clr_rva != 0 {
        if let Some(co) = rva_to_off(&out.sections, clr_rva) {
            let meta_rva = r32(data, co + 8).unwrap_or(0);
            if let Some(mo) = rva_to_off(&out.sections, meta_rva) {
                out.clr = parse_clr_metadata(data, mo, &out.sections);
            }
        }
    }

    let mut strs = Vec::new();
    if let Some(ref clr) = out.clr {
        strs.extend(clr.user_strings.clone());
    }
    strs.extend(extract_dll_strings(data, 600));
    out.strings = strs;
    out
}

fn parse_clr_metadata(data: &[u8], mo: usize, sections: &[PeSection]) -> Option<ClrMetadata> {
    if data.get(mo..mo + 4) != Some(b"BSJB") {
        return None;
    }
    let ver_len = r32(data, mo + 12)? as usize;
    let ver_off = mo + 16;
    let runtime_version = read_cstr(data, ver_off);
    let streams_hdr = ver_off + ((ver_len + 3) & !3);
    let num_streams = r16(data, streams_hdr + 2)? as usize;

    let mut pos = streams_hdr + 4;
    let mut tables_off = None;
    let mut strings_off = None;
    let mut strings_sz = 0usize;
    let mut us_off = None;
    let mut us_sz = 0usize;

    for _ in 0..num_streams.min(16) {
        let s_off = r32(data, pos)? as usize;
        let s_sz = r32(data, pos + 4)? as usize;
        pos += 8;
        let s_name = read_cstr(data, pos);
        let name_len = s_name.len() + 1;
        pos += (name_len + 3) & !3;
        let abs = mo + s_off;
        match s_name.as_str() {
            "#~" | "#-" => tables_off = Some(abs),
            "#Strings" => {
                strings_off = Some(abs);
                strings_sz = s_sz;
            }
            "#US" => {
                us_off = Some(abs);
                us_sz = s_sz;
            }
            _ => {}
        }
    }

    let str_heap = strings_off.and_then(|o| data.get(o..o + strings_sz.min(data.len().saturating_sub(o))))?;
    let mut user_strings = Vec::new();
    let mut us_map: BTreeMap<usize, String> = BTreeMap::new();
    if let Some(uo) = us_off {
        let u_end = (uo + us_sz).min(data.len());
        let mut p = uo + 1;
        while p < u_end {
            let start_rel = p - uo;
            let b0 = data[p];
            let (byte_len, hdr_len) = if (b0 & 0x80) == 0 {
                (b0 as usize, 1)
            } else if (b0 & 0xC0) == 0x80 && p + 1 < u_end {
                ((((b0 & 0x3F) as usize) << 8) | data[p + 1] as usize, 2)
            } else {
                break;
            };
            p += hdr_len;
            if byte_len == 0 || p + byte_len > u_end {
                break;
            }
            let payload_len = byte_len.saturating_sub(1);
            let mut u16s = Vec::with_capacity(payload_len / 2);
            for ch in data[p..p + payload_len].chunks_exact(2) {
                u16s.push(u16::from_le_bytes([ch[0], ch[1]]));
            }
            let txt = String::from_utf16_lossy(&u16s);
            if !txt.is_empty() {
                us_map.insert(start_rel, txt.clone());
                user_strings.push(DllStringEntry {
                    offset: p,
                    max_bytes: payload_len,
                    utf16: true,
                    value: txt,
                    origin: ".NET #US",
                });
            }
            p += byte_len;
        }
    }

    let mut types = Vec::new();
    let mut assembly_name = String::new();
    let mut assembly_refs = Vec::new();

    if let Some(to) = tables_off {
        let heap_sizes = *data.get(to + 6)?;
        let str_idx_w = if (heap_sizes & 0x01) != 0 { 4 } else { 2 };
        let guid_idx_w = if (heap_sizes & 0x02) != 0 { 4 } else { 2 };
        let blob_idx_w = if (heap_sizes & 0x04) != 0 { 4 } else { 2 };
        let valid_mask = r64(data, to + 8)?;
        let mut counts = [0usize; 64];
        let mut cp = to + 24;
        for i in 0..64 {
            if (valid_mask & (1u64 << i)) != 0 {
                counts[i] = r32(data, cp).unwrap_or(0) as usize;
                cp += 4;
            }
        }
        let read_idx = |off: usize, w: usize| -> usize {
            if w == 4 {
                r32(data, off).unwrap_or(0) as usize
            } else {
                r16(data, off).unwrap_or(0) as usize
            }
        };
        let coded_w = |tables: &[usize], tag_bits: u32| -> usize {
            let max_rows = tables.iter().map(|&t| counts[t]).max().unwrap_or(0);
            if max_rows < (1usize << (16 - tag_bits)) { 2 } else { 4 }
        };
        let simple_w = |t: usize| if counts[t] < 65536 { 2 } else { 4 };

        let td_or_ref = coded_w(&[0x02, 0x01, 0x1B], 2);
        let res_scope = coded_w(&[0x00, 0x1A, 0x23, 0x01], 2);
        let has_const = coded_w(&[0x04, 0x08, 0x17], 2);
        let has_cust = coded_w(&[0x06, 0x04, 0x01, 0x02, 0x08, 0x09, 0x0A, 0x00, 0x0E, 0x17, 0x14, 0x11, 0x1A, 0x1B, 0x20, 0x23, 0x26, 0x27, 0x28], 5);
        let has_marsh = coded_w(&[0x04, 0x08], 1);
        let has_decl = coded_w(&[0x02, 0x06, 0x20], 2);
        let mem_ref_p = coded_w(&[0x02, 0x01, 0x1A, 0x06, 0x1B], 3);
        let has_sem = coded_w(&[0x14, 0x17], 1);
        let m_def_or_ref = coded_w(&[0x06, 0x0A], 1);
        let mem_fwd = coded_w(&[0x04, 0x06], 1);
        let impl_w = coded_w(&[0x26, 0x23, 0x27], 2);
        let cust_type = coded_w(&[0x06, 0x0A], 3);

        let row_sz = |t: usize| -> usize {
            match t {
                0x00 => 2 + str_idx_w + guid_idx_w * 3,
                0x01 => res_scope + str_idx_w * 2,
                0x02 => 4 + str_idx_w * 2 + td_or_ref + simple_w(0x04) + simple_w(0x06),
                0x04 => 2 + str_idx_w + blob_idx_w,
                0x06 => 4 + 2 + 2 + str_idx_w + blob_idx_w + simple_w(0x08),
                0x08 => 2 + 2 + str_idx_w,
                0x09 => simple_w(0x02) + td_or_ref,
                0x0A => mem_ref_p + str_idx_w + blob_idx_w,
                0x0B => 2 + has_const + blob_idx_w,
                0x0C => has_cust + cust_type + blob_idx_w,
                0x0D => has_marsh + blob_idx_w,
                0x0E => 2 + has_decl + blob_idx_w,
                0x0F => 2 + 4 + simple_w(0x02),
                0x10 => 4 + simple_w(0x04),
                0x11 => blob_idx_w,
                0x12 => simple_w(0x02) + simple_w(0x14),
                0x14 => 2 + str_idx_w + td_or_ref,
                0x15 => simple_w(0x02) + simple_w(0x17),
                0x17 => 2 + str_idx_w + blob_idx_w,
                0x18 => 2 + simple_w(0x06) + has_sem,
                0x19 => simple_w(0x02) + m_def_or_ref + m_def_or_ref,
                0x1A => str_idx_w,
                0x1B => blob_idx_w,
                0x1C => 2 + mem_fwd + str_idx_w + simple_w(0x1A),
                0x1D => 4 + simple_w(0x04),
                0x20 => 4 + 8 + 4 + blob_idx_w + str_idx_w * 2,
                0x23 => 8 + 4 + blob_idx_w + str_idx_w * 2 + blob_idx_w,
                _ => 0,
            }
        };

        let mut table_offsets = [0usize; 64];
        let mut cursor = cp;
        for t in 0..64 {
            if counts[t] > 0 {
                table_offsets[t] = cursor;
                let sz = row_sz(t);
                if sz == 0 {
                    break;
                }
                cursor += counts[t] * sz;
            }
        }

        // Read Assembly name (0x20)
        if counts[0x20] > 0 {
            let ao = table_offsets[0x20];
            let name_i = read_idx(ao + 16 + blob_idx_w, str_idx_w);
            assembly_name = read_cstr(str_heap, name_i);
        }
        // AssemblyRefs (0x23)
        let ref_sz = row_sz(0x23);
        for r in 0..counts[0x23].min(256) {
            let ro = table_offsets[0x23] + r * ref_sz;
            let name_i = read_idx(ro + 12 + blob_idx_w, str_idx_w);
            assembly_refs.push(read_cstr(str_heap, name_i));
        }

        // MethodDefs (0x06) and Fields (0x04)
        let f_sz = row_sz(0x04);
        let mut fields = Vec::with_capacity(counts[0x04]);
        for i in 0..counts[0x04].min(16384) {
            let fo = table_offsets[0x04] + i * f_sz;
            let fl = r16(data, fo).unwrap_or(0);
            let ni = read_idx(fo + 2, str_idx_w);
            fields.push((read_cstr(str_heap, ni), fl));
        }

        let m_sz = row_sz(0x06);
        let mut methods = Vec::with_capacity(counts[0x06]);
        for i in 0..counts[0x06].min(16384) {
            let moff = table_offsets[0x06] + i * m_sz;
            let rva = r32(data, moff).unwrap_or(0);
            let fl = r16(data, moff + 6).unwrap_or(0);
            let ni = read_idx(moff + 8, str_idx_w);
            let name = read_cstr(str_heap, ni);
            let file_offset = if rva != 0 { rva_to_off(sections, rva) } else { None };
            let il_lines = file_offset
                .map(|off| disassemble_cil_method(data, off, &us_map))
                .unwrap_or_default();
            let vis = if (fl & 0x7) == 6 { "public" } else { "private" };
            let st = if (fl & 0x10) != 0 { " static" } else { "" };
            let sig_text = format!("{vis}{st} void {name}()");
            methods.push(ClrMethodInfo {
                name,
                rva,
                file_offset,
                flags: fl,
                sig_text,
                il_lines,
            });
        }

        // TypeDefs (0x02)
        let td_sz = row_sz(0x02);
        let mut td_rows = Vec::with_capacity(counts[0x02]);
        for i in 0..counts[0x02].min(8192) {
            let toff = table_offsets[0x02] + i * td_sz;
            let flags = r32(data, toff).unwrap_or(0);
            let name_i = read_idx(toff + 4, str_idx_w);
            let ns_i = read_idx(toff + 4 + str_idx_w, str_idx_w);
            let flist = read_idx(toff + 4 + str_idx_w * 2 + td_or_ref, simple_w(0x04));
            let mlist = read_idx(toff + 4 + str_idx_w * 2 + td_or_ref + simple_w(0x04), simple_w(0x06));
            td_rows.push((flags, read_cstr(str_heap, ns_i), read_cstr(str_heap, name_i), flist, mlist));
        }

        for i in 0..td_rows.len() {
            let (flags, ref ns, ref name, f0, m0) = td_rows[i];
            let f1 = td_rows.get(i + 1).map(|r| r.3).unwrap_or(fields.len() + 1);
            let m1 = td_rows.get(i + 1).map(|r| r.4).unwrap_or(methods.len() + 1);
            let f_slice = if f0 >= 1 && f1 >= f0 && f1 - 1 <= fields.len() {
                fields[f0 - 1..f1 - 1].to_vec()
            } else {
                Vec::new()
            };
            let m_slice = if m0 >= 1 && m1 >= m0 && m1 - 1 <= methods.len() {
                methods[m0 - 1..m1 - 1].to_vec()
            } else {
                Vec::new()
            };
            types.push(ClrTypeInfo {
                namespace: ns.clone(),
                name: name.clone(),
                flags,
                fields: f_slice,
                methods: m_slice,
            });
        }
        let _ = impl_w;
    }

    Some(ClrMetadata {
        runtime_version,
        assembly_name,
        types,
        assembly_refs,
        user_strings,
    })
}

fn disassemble_cil_method(data: &[u8], off: usize, us_map: &BTreeMap<usize, String>) -> Vec<String> {
    let Some(&hdr) = data.get(off) else {
        return Vec::new();
    };
    let (code_off, code_size) = if (hdr & 0x03) == 0x02 {
        (off + 1, (hdr >> 2) as usize)
    } else if (hdr & 0x03) == 0x03 && off + 12 <= data.len() {
        (off + 12, r32(data, off + 4).unwrap_or(0) as usize)
    } else {
        return Vec::new();
    };
    let end = (code_off + code_size.min(512)).min(data.len());
    let mut out = Vec::new();
    let mut pc = code_off;
    while pc < end && out.len() < 140 {
        let il_pc = pc - code_off;
        let op = data[pc];
        pc += 1;
        let line = match op {
            0x00 => "nop".into(),
            0x02 => "ldarg.0".into(),
            0x03 => "ldarg.1".into(),
            0x04 => "ldarg.2".into(),
            0x05 => "ldarg.3".into(),
            0x06..=0x09 => format!("ldloc.{}", op - 0x06),
            0x0A..=0x0D => format!("stloc.{}", op - 0x0A),
            0x14 => "ldnull".into(),
            0x15..=0x1E => format!("ldc.i4.{}", (op as i32) - 0x16),
            0x1F if pc < end => { let v = data[pc] as i8; pc += 1; format!("ldc.i4.s {v}") }
            0x20 if pc + 4 <= end => { let v = r32(data, pc).unwrap_or(0) as i32; pc += 4; format!("ldc.i4 {v}") }
            0x26 => "pop".into(),
            0x2A => "ret".into(),
            0x2B if pc < end => { let d = data[pc] as i8; pc += 1; format!("br.s IL_{:04x}", (pc - code_off) as i32 + d as i32) }
            0x2C if pc < end => { let d = data[pc] as i8; pc += 1; format!("brfalse.s IL_{:04x}", (pc - code_off) as i32 + d as i32) }
            0x2D if pc < end => { let d = data[pc] as i8; pc += 1; format!("brtrue.s IL_{:04x}", (pc - code_off) as i32 + d as i32) }
            0x28 | 0x6F | 0x73 if pc + 4 <= end => {
                let tok = r32(data, pc).unwrap_or(0);
                pc += 4;
                let mn = match op { 0x28 => "call", 0x6F => "callvirt", _ => "newobj" };
                format!("{mn} 0x{tok:08X}")
            }
            0x72 if pc + 4 <= end => {
                let tok = r32(data, pc).unwrap_or(0);
                pc += 4;
                let us_idx = (tok & 0x00FF_FFFF) as usize;
                if let Some(s) = us_map.get(&us_idx) {
                    format!("ldstr \"{}\"", s.replace('\n', "\\n"))
                } else {
                    format!("ldstr 0x{tok:08X}")
                }
            }
            0x7B | 0x7C | 0x7D | 0x7E | 0x80 if pc + 4 <= end => {
                let tok = r32(data, pc).unwrap_or(0);
                pc += 4;
                let mn = match op {
                    0x7B => "ldfld",
                    0x7C => "ldflda",
                    0x7D => "stfld",
                    0x7E => "ldsfld",
                    _ => "stsfld",
                };
                format!("{mn} 0x{tok:08X}")
            }
            0x58 => "add".into(),
            0x59 => "sub".into(),
            0x5A => "mul".into(),
            0x5B => "div".into(),
            0xFE if pc < end => {
                let op2 = data[pc];
                pc += 1;
                match op2 {
                    0x01 => "ceq".into(),
                    0x02 => "cgt".into(),
                    0x04 => "clt".into(),
                    _ => format!("op.fe 0x{op2:02X}"),
                }
            }
            _ => format!("op 0x{op:02X}"),
        };
        out.push(format!("IL_{il_pc:04x}: {line}"));
    }
    out
}

fn extract_dll_strings(data: &[u8], limit: usize) -> Vec<DllStringEntry> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < data.len() && out.len() < limit {
        if data[i].is_ascii_graphic() || data[i] == b' ' {
            let start = i;
            while i < data.len() && (data[i].is_ascii_graphic() || data[i] == b' ') {
                i += 1;
            }
            let len = i - start;
            if len >= 5 && i < data.len() && data[i] == 0 {
                let val = String::from_utf8_lossy(&data[start..i]).into_owned();
                out.push(DllStringEntry {
                    offset: start,
                    max_bytes: len,
                    utf16: false,
                    value: val,
                    origin: "ASCII",
                });
            }
        } else {
            i += 1;
        }
    }
    out
}

fn write_in_place_string(buf: &mut [u8], off: usize, max_bytes: usize, utf16: bool, new_txt: &str) -> bool {
    if utf16 {
        let units: Vec<u16> = new_txt.encode_utf16().collect();
        let needed = units.len() * 2;
        if needed > max_bytes || off + max_bytes > buf.len() {
            return false;
        }
        for b in &mut buf[off..off + max_bytes] {
            *b = 0;
        }
        for (k, u) in units.iter().enumerate() {
            let bytes = u.to_le_bytes();
            buf[off + k * 2] = bytes[0];
            buf[off + k * 2 + 1] = bytes[1];
        }
        true
    } else {
        let raw = new_txt.as_bytes();
        if raw.len() > max_bytes || off + max_bytes > buf.len() {
            return false;
        }
        for b in &mut buf[off..off + max_bytes] {
            *b = 0;
        }
        buf[off..off + raw.len()].copy_from_slice(raw);
        true
    }
}

fn parse_hex_bytes(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for tok in input.split_whitespace() {
        let clean = tok.trim_start_matches("0x").trim_start_matches("0X");
        let b = u8::from_str_radix(clean, 16).ok()?;
        out.push(b);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pe_dll_string_patch_and_header_parse() {
        // Minimal synthetic PE32 DLL header + .rdata string
        let mut dll = vec![0u8; 0x300];
        dll[0] = b'M';
        dll[1] = b'Z';
        dll[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        dll[0x80..0x84].copy_from_slice(b"PE\0\0");
        dll[0x84..0x86].copy_from_slice(&0x014Cu16.to_le_bytes()); // i386
        dll[0x86..0x88].copy_from_slice(&1u16.to_le_bytes()); // 1 section
        dll[0x94..0x96].copy_from_slice(&0xE0u16.to_le_bytes()); // opt header size
        dll[0x98..0x9A].copy_from_slice(&0x010Bu16.to_le_bytes()); // PE32
        let sec_off = 0x80 + 24 + 0xE0;
        dll[sec_off..sec_off + 6].copy_from_slice(b".rdata");
        dll[sec_off + 8..sec_off + 12].copy_from_slice(&0x100u32.to_le_bytes());
        dll[sec_off + 12..sec_off + 16].copy_from_slice(&0x1000u32.to_le_bytes());
        dll[sec_off + 16..sec_off + 20].copy_from_slice(&0x100u32.to_le_bytes());
        dll[sec_off + 20..sec_off + 24].copy_from_slice(&0x200u32.to_le_bytes());
        let s = b"CreateInterface\0";
        dll[0x210..0x210 + s.len()].copy_from_slice(s);

        let pe = parse_pe_dll(&dll);
        assert!(pe.is_pe);
        assert!(!pe.is_64);
        assert_eq!(pe.sections.len(), 1);
        assert!(pe.strings.iter().any(|e| e.value == "CreateInterface"));
        assert!(write_in_place_string(&mut dll, 0x210, 15, false, "TSeditHook"));
        assert!(!write_in_place_string(&mut dll, 0x210, 15, false, "MuchTooLongForSlot"));
    }
}
