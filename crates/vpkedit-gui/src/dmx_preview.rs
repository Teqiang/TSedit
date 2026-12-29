use crate::i18n::tr;
use crate::options::AppLanguage;
use crate::theme::{
    accent_color, border_color, cool_color, ruled_button, segment_button, slite_bar, text_muted,
    text_primary, text_secondary, HL_BAD, HL_OK, HL_PANEL, HL_WELL, LT_PANEL, LT_WELL,
};
use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke};
use vpkedit_core::dmx::DmxDocument;

pub struct DmxPreview {
    doc: Option<DmxDocument>,
    error: Option<String>,
    filter: String,
    selected_elem: Option<usize>,
    expand_mode: Option<bool>,
}

impl DmxPreview {
    pub fn new() -> Self {
        Self {
            doc: None,
            error: None,
            filter: String::new(),
            selected_elem: None,
            expand_mode: None,
        }
    }

    pub fn load(&mut self, bytes: &[u8]) {
        self.doc = None;
        self.error = None;
        self.filter.clear();
        self.selected_elem = None;
        self.expand_mode = None;
        match DmxDocument::parse(bytes) {
            Ok(d) => self.doc = Some(d),
            Err(e) => self.error = Some(format!("Failed to parse DMX file: {e}")),
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, lang: AppLanguage, icons: &crate::icons::IconAtlas, entry_path: &str) {
        let s = tr(lang);
        let dark = ui.visuals().dark_mode;
        if let Some(ref err) = self.error {
            ui.centered_and_justified(|ui| {
                ui.colored_label(HL_BAD, err);
            });
            return;
        }
        let Some(ref doc) = self.doc else { return };

        let badge_name = entry_path.rsplit('/').next().unwrap_or(entry_path);
        slite_bar(ui, "dmx_slite_toolbar", dark, Some((icons, entry_path, false, badge_name)), |ui| {
            ui.label(
                egui::RichText::new(s.dmx_title)
                    .strong()
                    .size(13.0)
                    .color(Color32::WHITE),
            );
            ui.separator();
            ui.label(
                egui::RichText::new(format!(
                    "{}: {} v{}  |  {}: {}",
                    s.dmx_format,
                    doc.format_type.to_uppercase(),
                    doc.format_version,
                    s.dmx_elements,
                    doc.elements.len()
                ))
                .font(egui::FontId::monospace(11.5))
                .color(Color32::from_rgb(255, 245, 232)),
            );
            ui.separator();
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(18, 20, 26, 195))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 90)))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    let prev_txt = ui.visuals().override_text_color;
                    ui.visuals_mut().override_text_color = Some(Color32::WHITE);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.filter)
                                .frame(false)
                                .hint_text(
                                    egui::RichText::new(s.dmx_filter_hint)
                                        .color(Color32::from_rgb(176, 184, 198)),
                                )
                                .desired_width(200.0),
                        );
                        if !self.filter.is_empty() && ui.small_button("X").clicked() {
                            self.filter.clear();
                        }
                    });
                    ui.visuals_mut().override_text_color = prev_txt;
                });
            ui.separator();
            if ui.add(segment_button(s.dmx_expand_all, self.expand_mode == Some(true), dark)).clicked() {
                self.expand_mode = Some(true);
            }
            if ui.add(segment_button(s.dmx_collapse_all, self.expand_mode == Some(false), dark)).clicked() {
                self.expand_mode = Some(false);
            }
        });
        ui.add_space(6.0);

        let q = self.filter.trim().to_ascii_lowercase();
        let filtered_indices: Vec<usize> = doc
            .elements
            .iter()
            .enumerate()
            .filter(|(_, elem)| {
                if q.is_empty() {
                    return true;
                }
                elem.name.to_ascii_lowercase().contains(&q)
                    || elem.type_name.to_ascii_lowercase().contains(&q)
                    || elem.attributes.iter().any(|a| {
                        a.name.to_ascii_lowercase().contains(&q)
                            || a.value.to_ascii_lowercase().contains(&q)
                    })
            })
            .map(|(i, _)| i)
            .collect();

        // Split into crisp element outline list on the left & attribute inspector table on the right
        let avail_w = ui.available_width();
        let show_outline = avail_w > 540.0;
        let forced_open = self.expand_mode.take();

        if show_outline {
            egui::SidePanel::left("dmx_outline_panel")
                .resizable(true)
                .default_width(265.0)
                .min_width(180.0)
                .max_width((avail_w * 0.42).max(200.0))
                .frame(
                    egui::Frame::NONE
                        .fill(if dark { HL_PANEL } else { LT_PANEL })
                        .stroke(Stroke::new(1.0_f32, border_color(dark)))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(8)),
                )
                .show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{} ({})", s.dmx_elements, filtered_indices.len()))
                                .strong()
                                .size(12.5)
                                .color(text_primary(dark)),
                        );
                    });
                    ui.separator();
                    egui::ScrollArea::vertical().id_salt("dmx_elem_list_scroll").show_rows(
                        ui,
                        28.0,
                        filtered_indices.len(),
                        |ui, r| {
                            for pos in r {
                                let idx = filtered_indices[pos];
                                let elem = &doc.elements[idx];
                                let sel = self.selected_elem == Some(idx);
                                let lbl = if elem.name.trim().is_empty() {
                                    format!("#{idx} [{}]", elem.type_name)
                                } else {
                                    format!("{}  ·  {}", elem.name, elem.type_name)
                                };
                                let resp = ui.selectable_label(
                                    sel,
                                    egui::RichText::new(lbl)
                                        .size(12.0)
                                        .color(if sel { accent_color(dark) } else { text_primary(dark) }),
                                );
                                if resp.clicked() {
                                    self.selected_elem = Some(idx);
                                }
                            }
                        },
                    );
                });
        }

        let display_indices: Vec<usize> = if let Some(sel) = self.selected_elem.filter(|i| filtered_indices.contains(i)) {
            if forced_open.is_some() || !q.is_empty() {
                filtered_indices
            } else {
                vec![sel]
            }
        } else {
            filtered_indices
        };

        egui::ScrollArea::vertical().id_salt("dmx_main_cards_scroll").show(ui, |ui| {
            if display_indices.is_empty() {
                ui.add_space(20.0);
                ui.centered_and_justified(|ui| {
                    ui.label(egui::RichText::new(s.dir_empty).color(text_muted(dark)));
                });
                return;
            }
            if self.selected_elem.is_some() && display_indices.len() == 1 {
                ui.horizontal(|ui| {
                    if ui.add(ruled_button(s.dmx_show_all_btn, dark)).clicked() {
                        self.selected_elem = None;
                    }
                });
                ui.add_space(4.0);
            }

            let limit = if self.selected_elem.is_some() || !q.is_empty() { 400 } else { 80 };
            for &i in display_indices.iter().take(limit) {
                let elem = &doc.elements[i];
                let card_bg = if dark { HL_PANEL } else { LT_PANEL };
                let well_bg = if dark { HL_WELL } else { LT_WELL };
                egui::Frame::NONE
                    .fill(card_bg)
                    .stroke(Stroke::new(1.0_f32, border_color(dark)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        let open_arg = forced_open.or_else(|| {
                            if display_indices.len() <= 4 || !q.is_empty() || self.selected_elem == Some(i) {
                                Some(true)
                            } else {
                                None
                            }
                        });
                        let header_title = if elem.name.trim().is_empty() {
                            format!("Element #{i} [{}]", elem.type_name)
                        } else {
                            format!("{}  [{}]", elem.name, elem.type_name)
                        };
                        let mut hdr = egui::CollapsingHeader::new(
                            egui::RichText::new(header_title).strong().size(13.0).color(text_primary(dark)),
                        )
                        .id_salt(("dmx_elem_card", i))
                        .default_open(i < 4 || display_indices.len() == 1);
                        if let Some(op) = open_arg {
                            hdr = hdr.open(Some(op));
                        }
                        hdr.show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("UUID: {}", elem.uuid))
                                        .font(egui::FontId::monospace(10.5))
                                        .color(text_muted(dark)),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(
                                        egui::RichText::new(format!("{} {}", elem.attributes.len(), s.dmx_attributes))
                                            .font(egui::FontId::monospace(10.5))
                                            .color(cool_color(dark)),
                                    );
                                });
                            });
                            ui.add_space(4.0);

                            // Crisp high-contrast header row (readable in BOTH Light & Dark modes)
                            egui::Frame::NONE
                                .fill(well_bg)
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.add_sized([190.0, 16.0], egui::Label::new(
                                            egui::RichText::new(s.col_name).strong().size(11.5).color(text_primary(dark)),
                                        ));
                                        ui.add_sized([100.0, 16.0], egui::Label::new(
                                            egui::RichText::new(s.col_type).strong().size(11.5).color(text_primary(dark)),
                                        ));
                                        ui.label(
                                            egui::RichText::new(s.dmx_attributes).strong().size(11.5).color(text_primary(dark)),
                                        );
                                    });
                                });
                            ui.add_space(2.0);

                            for (ai, attr) in elem.attributes.iter().enumerate() {
                                let row_bg = if ai % 2 == 1 {
                                    if dark { Color32::from_rgba_unmultiplied(255, 255, 255, 6) } else { Color32::from_rgba_unmultiplied(0, 0, 0, 7) }
                                } else {
                                    Color32::TRANSPARENT
                                };
                                let type_col = match attr.value_type.as_str() {
                                    "bool" => HL_OK,
                                    "int" | "float" => cool_color(dark),
                                    "color" | "vector3" | "vector4" => accent_color(dark),
                                    "element" | "element[]" => Color32::from_rgb(168, 122, 236),
                                    _ => text_secondary(dark),
                                };
                                egui::Frame::NONE
                                    .fill(row_bg)
                                    .corner_radius(CornerRadius::same(4))
                                    .inner_margin(Margin::symmetric(8, 3))
                                    .show(ui, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.add_sized(
                                                [190.0, 18.0],
                                                egui::Label::new(
                                                    egui::RichText::new(&attr.name)
                                                        .size(12.0)
                                                        .color(text_primary(dark)),
                                                )
                                                .truncate(),
                                            );
                                            ui.add_sized(
                                                [100.0, 18.0],
                                                egui::Label::new(
                                                    egui::RichText::new(&attr.value_type)
                                                        .font(egui::FontId::monospace(11.0))
                                                        .color(type_col),
                                                ),
                                            );
                                            ui.label(
                                                egui::RichText::new(&attr.value)
                                                    .font(egui::FontId::monospace(11.5))
                                                    .color(text_secondary(dark)),
                                            );
                                        });
                                    });
                            }
                        });
                    });
                ui.add_space(6.0);
            }
            if display_indices.len() > limit {
                ui.label(
                    egui::RichText::new(format!("... +{} {}", display_indices.len() - limit, s.dmx_elements))
                        .size(11.5)
                        .color(text_muted(dark)),
                );
            }
        });
    }
}
