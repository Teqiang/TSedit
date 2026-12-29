use crate::i18n::tr;
use crate::options::AppLanguage;
use crate::theme::{accent_button, ruled_button, slite_bar};
use eframe::egui;
use vpkedit_core::vcrypt::{vice_decrypt, vice_encrypt, vfont_decrypt, vfont_encrypt, KNOWN_VICE_CODES};

pub struct VCryptDialogState {
    pub path: String,
    pub encrypting: bool,
    pub selected_index: usize,
    pub custom_key: String,
}

pub enum VCryptAction {
    RenameAndWrite {
        old_path: String,
        new_path: String,
        data: Vec<u8>,
    },
}

pub struct VCryptPreview {
    pub dialog: Option<VCryptDialogState>,
}

impl VCryptPreview {
    pub fn new() -> Self {
        Self { dialog: None }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, lang: AppLanguage, icons: &crate::icons::IconAtlas, entry_path: &str) {
        let s = tr(lang);
        let dark = ui.visuals().dark_mode;
        let badge_name = entry_path.rsplit('/').next().unwrap_or(entry_path);
        slite_bar(ui, "vcrypt_slite_toolbar", dark, Some((icons, entry_path, false, badge_name)), |ui| {
            ui.strong(s.vcrypt_title);
            ui.separator();
            ui.label(format!("{} / {}", s.vcrypt_decrypt, s.vcrypt_encrypt));
        });
        ui.centered_and_justified(|ui| {
            ui.label(format!(
                "{}: {} / {}",
                s.vcrypt_title, s.vcrypt_decrypt, s.vcrypt_encrypt
            ));
        });
    }

    pub fn open_vice_dialog(&mut self, path: String, encrypting: bool) {
        self.dialog = Some(VCryptDialogState {
            path,
            encrypting,
            selected_index: 0,
            custom_key: KNOWN_VICE_CODES[0].1.to_string(),
        });
    }

    pub fn show_dialog(
        &mut self,
        ctx: &egui::Context,
        lang: AppLanguage,
        read_entry: &dyn Fn(&str) -> Option<Vec<u8>>,
    ) -> Option<VCryptAction> {
        let s = tr(lang);
        let dark = ctx.style().visuals.dark_mode;
        let mut action = None;
        let mut close = false;

        if let Some(ref mut dlg) = self.dialog {
            let title = if dlg.encrypting {
                format!("{} (ICE)", s.vcrypt_encrypt)
            } else {
                format!("{} (ICE)", s.vcrypt_decrypt)
            };
            egui::Window::new(title)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(&dlg.path);
                    ui.horizontal(|ui| {
                        ui.label(format!("{}:", s.vcrypt_preset));
                        let current_label = if dlg.selected_index == KNOWN_VICE_CODES.len() {
                            s.vcrypt_custom_key
                        } else {
                            KNOWN_VICE_CODES[dlg.selected_index].0
                        };
                        egui::ComboBox::from_id_salt("vice_code_combo")
                            .selected_text(current_label)
                            .show_ui(ui, |ui| {
                                for (idx, (name, code)) in KNOWN_VICE_CODES.iter().enumerate() {
                                    if ui
                                        .selectable_value(&mut dlg.selected_index, idx, *name)
                                        .clicked()
                                    {
                                        dlg.custom_key = (*code).to_string();
                                    }
                                }
                                ui.selectable_value(
                                    &mut dlg.selected_index,
                                    KNOWN_VICE_CODES.len(),
                                    s.vcrypt_custom_key,
                                );
                            });
                    });
                    ui.horizontal(|ui| {
                        ui.label(format!("{}:", s.vcrypt_custom_key));
                        ui.add_enabled(
                            dlg.selected_index == KNOWN_VICE_CODES.len(),
                            egui::TextEdit::singleline(&mut dlg.custom_key).char_limit(8),
                        );
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        let valid_len = dlg.custom_key.len() == 8;
                        if ui.add_enabled(valid_len, accent_button(s.dlg_ok)).clicked() {
                            if let Some(bytes) = read_entry(&dlg.path) {
                                let out = if dlg.encrypting {
                                    vice_encrypt(&bytes, &dlg.custom_key)
                                } else {
                                    vice_decrypt(&bytes, &dlg.custom_key)
                                };
                                let new_path = swap_ice_ext(&dlg.path, dlg.encrypting);
                                action = Some(VCryptAction::RenameAndWrite {
                                    old_path: dlg.path.clone(),
                                    new_path,
                                    data: out,
                                });
                            }
                            close = true;
                        }
                        if ui.add(ruled_button(s.dlg_cancel, dark)).clicked() {
                            close = true;
                        }
                    });
                });
        }
        if close {
            self.dialog = None;
        }
        action
    }

    pub fn run_vfont(path: &str, encrypt: bool, data: &[u8]) -> Option<VCryptAction> {
        if encrypt {
            let new_path = if let Some(stem) = path.strip_suffix(".ttf") {
                format!("{stem}.vfont")
            } else {
                format!("{path}.vfont")
            };
            Some(VCryptAction::RenameAndWrite {
                old_path: path.to_string(),
                new_path,
                data: vfont_encrypt(data),
            })
        } else {
            let dec = vfont_decrypt(data)?;
            let new_path = if let Some(stem) = path.strip_suffix(".vfont") {
                format!("{stem}.ttf")
            } else {
                format!("{path}.ttf")
            };
            Some(VCryptAction::RenameAndWrite {
                old_path: path.to_string(),
                new_path,
                data: dec,
            })
        }
    }
}

fn swap_ice_ext(path: &str, encrypting: bool) -> String {
    if encrypting {
        if let Some(s) = path.strip_suffix(".txt") {
            return format!("{s}.ctx");
        }
        if let Some(s) = path.strip_suffix(".kv") {
            return format!("{s}.ekv");
        }
        if let Some(s) = path.strip_suffix(".nut") {
            return format!("{s}.nuc");
        }
    } else {
        if let Some(s) = path.strip_suffix(".ctx") {
            return format!("{s}.txt");
        }
        if let Some(s) = path.strip_suffix(".ekv") {
            return format!("{s}.kv");
        }
        if let Some(s) = path.strip_suffix(".nuc") {
            return format!("{s}.nut");
        }
    }
    path.to_string()
}
