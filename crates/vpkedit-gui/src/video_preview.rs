use crate::dir_preview::format_size;
use crate::options::AppLanguage;
use crate::theme::{
    accent_color, border_color, ruled_button, safe_side_panel_max_width,
    segment_button, text_muted, text_primary, text_secondary, HL_ACCENT, HL_COOL, HL_OK,
    HL_PANEL, HL_WELL, LT_PANEL, LT_WELL,
};
use eframe::egui::{self, Color32, ColorImage, CornerRadius, Margin, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Debug, Clone, Default)]
pub struct VideoMetadata {
    pub container: String,
    pub codec: String,
    pub audio_codec: String,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub frame_count: u32,
    pub duration_secs: f32,
    pub bitrate_kbps: u32,
    pub audio_tracks: usize,
    pub audio_sample_rate: u32,
    pub audio_channels: u16,
    pub has_alpha: bool,
    pub byte_len: usize,
    pub notes: Vec<String>,
}

struct DecodedFrame {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

#[derive(Default)]
struct DecodeJobState {
    frames: Vec<DecodedFrame>,
    finished: bool,
    used_ffmpeg: bool,
    status: Option<String>,
}

#[derive(Debug, Clone, Copy)]
struct AviFrameChunk {
    offset: usize,
    len: usize,
    is_dib: bool,
}

pub struct VideoPreview {
    file_path: String,
    raw_bytes: Vec<u8>,
    meta: VideoMetadata,
    avi_chunks: Vec<AviFrameChunk>,
    decoded_frames: Vec<DecodedFrame>,
    frame_textures: Vec<Option<TextureHandle>>,
    decode_job: Option<Arc<Mutex<DecodeJobState>>>,
    decode_used_ffmpeg: bool,
    decode_note: Option<String>,
    current_frame: usize,
    playing: bool,
    looping: bool,
    speed: f32,
    last_tick_time: Option<f64>,
    zoom: f32,
    fit_to_view: bool,
    show_properties: bool,
    last_error: Option<String>,
}

impl VideoPreview {
    pub fn new() -> Self {
        Self {
            file_path: String::new(),
            raw_bytes: Vec::new(),
            meta: VideoMetadata::default(),
            avi_chunks: Vec::new(),
            decoded_frames: Vec::new(),
            frame_textures: Vec::new(),
            decode_job: None,
            decode_used_ffmpeg: false,
            decode_note: None,
            current_frame: 0,
            playing: false,
            looping: true,
            speed: 1.0,
            last_tick_time: None,
            zoom: 1.0,
            fit_to_view: true,
            show_properties: true,
            last_error: None,
        }
    }

    pub fn load(&mut self, ctx: &egui::Context, path: &str, bytes: Vec<u8>) {
        self.file_path = path.to_string();
        self.raw_bytes = bytes;
        self.avi_chunks.clear();
        self.decoded_frames.clear();
        self.frame_textures.clear();
        self.decode_job = None;
        self.decode_used_ffmpeg = false;
        self.decode_note = None;
        self.current_frame = 0;
        self.playing = false;
        self.last_tick_time = None;
        self.zoom = 1.0;
        self.fit_to_view = true;
        self.last_error = None;

        self.meta = parse_video_metadata(path, &self.raw_bytes);

        // Native uncompressed / MJPEG AVI frame extraction
        let lower = path.to_ascii_lowercase();
        if lower.ends_with(".avi") {
            let chunks = extract_avi_video_chunks(&self.raw_bytes, &self.meta.codec);
            if !chunks.is_empty() {
                self.avi_chunks = chunks;
                self.decode_avi_initial(ctx);
                return;
            }
        }

        // Optional FFmpeg CLI streaming decoder if installed on PATH or alongside executable
        if let Some(ffmpeg_exe) = detect_ffmpeg_binary() {
            let job = Arc::new(Mutex::new(DecodeJobState::default()));
            self.decode_job = Some(Arc::clone(&job));
            self.playing = true;
            let bytes_clone = self.raw_bytes.clone();
            let ext = PathBuf::from(path)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("bin")
                .to_string();
            let target_fps = if self.meta.fps > 1.0 {
                self.meta.fps.min(24.0)
            } else {
                15.0
            };
            let egui_ctx = ctx.clone();
            std::thread::spawn(move || {
                run_ffmpeg_frame_decode(&ffmpeg_exe, &ext, &bytes_clone, target_fps, &job, &egui_ctx);
            });
        }
    }

    fn decode_avi_initial(&mut self, _ctx: &egui::Context) {
        let max_preload = self.avi_chunks.len().min(180);
        let w = self.meta.width;
        let h = self.meta.height;
        for chunk in self.avi_chunks.iter().take(max_preload) {
            if let Some(frame) = decode_avi_chunk_rgba(&self.raw_bytes, *chunk, w, h) {
                self.decoded_frames.push(frame);
            }
        }
        self.frame_textures = vec![None; self.decoded_frames.len()];
        if !self.decoded_frames.is_empty() {
            self.playing = true;
        }
    }

    fn poll_decode_job(&mut self) {
        let Some(ref job_arc) = self.decode_job else { return };
        let Ok(mut st) = job_arc.lock() else { return };
        if !st.frames.is_empty() {
            let new_frames: Vec<DecodedFrame> = st.frames.drain(..).collect();
            for f in new_frames {
                if self.meta.width == 0 {
                    self.meta.width = f.width;
                    self.meta.height = f.height;
                }
                self.decoded_frames.push(f);
                self.frame_textures.push(None);
            }
        }
        if st.used_ffmpeg {
            self.decode_used_ffmpeg = true;
        }
        if let Some(ref msg) = st.status {
            self.decode_note = Some(msg.clone());
        }
        if st.finished {
            drop(st);
            self.decode_job = None;
        }
    }

    fn ensure_frame_texture(&mut self, ctx: &egui::Context, idx: usize) -> Option<TextureHandle> {
        if idx >= self.decoded_frames.len() {
            return None;
        }
        if let Some(Some(ref tex)) = self.frame_textures.get(idx) {
            return Some(tex.clone());
        }
        let f = &self.decoded_frames[idx];
        let ci = ColorImage::from_rgba_unmultiplied([f.width as usize, f.height as usize], &f.rgba);
        let tex = ctx.load_texture(
            format!("tsedit_vid_frame_{}_{}", self.file_path, idx),
            ci,
            TextureOptions::LINEAR,
        );
        if idx < self.frame_textures.len() {
            self.frame_textures[idx] = Some(tex.clone());
        }
        Some(tex)
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        lang: AppLanguage,
        _icons: &crate::icons::IconAtlas,
        entry_path: &str,
    ) {
        let es = lang.resolve() == AppLanguage::Spanish;
        let dark = ui.style().visuals.dark_mode;
        self.poll_decode_job();

        let total_frames = self.decoded_frames.len();
        if self.playing && total_frames > 1 {
            let now = ui.input(|i| i.time);
            let effective_fps = if self.decode_used_ffmpeg {
                self.meta.fps.clamp(4.0, 24.0) * self.speed
            } else if self.meta.fps > 0.5 {
                self.meta.fps.min(60.0) * self.speed
            } else {
                15.0 * self.speed
            };
            let frame_dt = (1.0 / effective_fps.max(0.5)) as f64;
            let last = *self.last_tick_time.get_or_insert(now);
            if now - last >= frame_dt {
                self.last_tick_time = Some(now);
                if self.current_frame + 1 < total_frames {
                    self.current_frame += 1;
                } else if self.looping {
                    self.current_frame = 0;
                } else {
                    self.playing = false;
                }
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
        } else {
            self.last_tick_time = None;
        }

        // Top toolbar
        egui::Frame::NONE
            .fill(if dark { HL_PANEL } else { LT_PANEL })
            .stroke(Stroke::new(1.0_f32, border_color(dark)))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let badge = self.meta.container.as_str();
                    egui::Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(240, 114, 152, 34))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(badge)
                                    .strong()
                                    .size(11.0)
                                    .color(Color32::from_rgb(240, 114, 152)),
                            );
                        });

                    ui.label(
                        egui::RichText::new(entry_path.rsplit('/').next().unwrap_or(entry_path))
                            .strong()
                            .size(12.5)
                            .color(text_primary(dark)),
                    );

                    if self.meta.width > 0 && self.meta.height > 0 {
                        ui.label(
                            egui::RichText::new(format!(
                                "{}x{}  •  {:.2} fps  •  {}",
                                self.meta.width,
                                self.meta.height,
                                self.meta.fps,
                                format_duration_hms(self.meta.duration_secs)
                            ))
                            .size(11.5)
                            .color(text_muted(dark)),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let prop_lbl = if es { "Propiedades" } else { "Properties" };
                        if ui.add(segment_button(prop_lbl, self.show_properties, dark)).clicked() {
                            self.show_properties = !self.show_properties;
                        }
                        if ui
                            .add(ruled_button(
                                if es { "Extraer video..." } else { "Extract Video..." },
                                dark,
                            ))
                            .clicked()
                        {
                            let fname = PathBuf::from(entry_path)
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("video.bik")
                                .to_string();
                            if let Some(dest) = rfd::FileDialog::new().set_file_name(&fname).save_file() {
                                if let Err(e) = std::fs::write(&dest, &self.raw_bytes) {
                                    self.last_error = Some(e.to_string());
                                }
                            }
                        }
                        if ui
                            .add(ruled_button(
                                if es { "Abrir externo" } else { "Open External" },
                                dark,
                            ))
                            .clicked()
                        {
                            if let Err(e) = open_in_external_player(entry_path, &self.raw_bytes) {
                                self.last_error = Some(e);
                            }
                        }
                    });
                });
            });

        // Right Properties Panel
        if self.show_properties {
            let max_w = safe_side_panel_max_width(ui.ctx(), 240.0, 0.34, 340.0);
            egui::SidePanel::right("video_props_panel")
                .resizable(true)
                .default_width(275.0)
                .min_width(230.0)
                .max_width(max_w)
                .frame(
                    egui::Frame::NONE
                        .fill(if dark { HL_PANEL } else { LT_PANEL })
                        .stroke(Stroke::new(1.0_f32, border_color(dark)))
                        .inner_margin(Margin::same(10)),
                )
                .show_inside(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(if es { "PROPIEDADES DEL VIDEO" } else { "VIDEO PROPERTIES" })
                                .strong()
                                .size(12.0)
                                .color(accent_color(dark)),
                        );
                        ui.separator();

                        let kv = |ui: &mut egui::Ui, k: &str, v: String| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(k).size(11.5).color(text_muted(dark)));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(egui::RichText::new(v).size(11.5).strong().color(text_primary(dark)));
                                });
                            });
                        };

                        kv(ui, if es { "Contenedor" } else { "Container" }, self.meta.container.clone());
                        kv(ui, "Codec Video", self.meta.codec.clone());
                        if self.meta.width > 0 && self.meta.height > 0 {
                            kv(
                                ui,
                                if es { "Resolución" } else { "Resolution" },
                                format!("{} x {}", self.meta.width, self.meta.height),
                            );
                        }
                        if self.meta.fps > 0.0 {
                            kv(ui, "FPS", format!("{:.3}", self.meta.fps));
                        }
                        if self.meta.frame_count > 0 {
                            kv(
                                ui,
                                if es { "Fotogramas" } else { "Frames" },
                                format!("{}", self.meta.frame_count),
                            );
                        }
                        if self.meta.duration_secs > 0.0 {
                            kv(
                                ui,
                                if es { "Duración" } else { "Duration" },
                                format_duration_hms(self.meta.duration_secs),
                            );
                        }
                        if self.meta.bitrate_kbps > 0 {
                            kv(ui, "Bitrate", format!("{} kbps", self.meta.bitrate_kbps));
                        }
                        kv(
                            ui,
                            if es { "Tamaño" } else { "Size" },
                            format_size(self.meta.byte_len as u64),
                        );
                        kv(
                            ui,
                            if es { "Canal Alfa" } else { "Alpha Channel" },
                            if self.meta.has_alpha {
                                if es { "Sí".into() } else { "Yes".into() }
                            } else {
                                "No".into()
                            },
                        );

                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(if es { "PISTAS DE AUDIO" } else { "AUDIO STREAMS" })
                                .strong()
                                .size(11.5)
                                .color(HL_COOL),
                        );
                        ui.separator();
                        kv(
                            ui,
                            if es { "Pistas" } else { "Tracks" },
                            format!("{}", self.meta.audio_tracks),
                        );
                        if !self.meta.audio_codec.is_empty() {
                            kv(ui, "Codec Audio", self.meta.audio_codec.clone());
                        }
                        if self.meta.audio_sample_rate > 0 {
                            kv(
                                ui,
                                if es { "Frecuencia" } else { "Sample Rate" },
                                format!("{} Hz", self.meta.audio_sample_rate),
                            );
                        }
                        if self.meta.audio_channels > 0 {
                            kv(
                                ui,
                                if es { "Canales" } else { "Channels" },
                                format!("{}", self.meta.audio_channels),
                            );
                        }

                        if !self.meta.notes.is_empty() {
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new(if es { "DETALLES" } else { "STREAM DETAILS" })
                                    .strong()
                                    .size(11.5)
                                    .color(text_secondary(dark)),
                            );
                            ui.separator();
                            for note in &self.meta.notes {
                                ui.label(egui::RichText::new(format!("• {note}")).size(11.0).color(text_muted(dark)));
                            }
                        }

                        if let Some(ref err) = self.last_error {
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new(err).size(11.0).color(Color32::from_rgb(235, 95, 85)));
                        }
                    });
                });
        }

        // Bottom playback bar (when frames decoded)
        if !self.decoded_frames.is_empty() {
            egui::TopBottomPanel::bottom("video_playback_bar")
                .frame(
                    egui::Frame::NONE
                        .fill(if dark { HL_PANEL } else { LT_PANEL })
                        .stroke(Stroke::new(1.0_f32, border_color(dark)))
                        .inner_margin(Margin::symmetric(10, 6)),
                )
                .show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        let play_lbl = if self.playing {
                            if es { "Pausar" } else { "Pause" }
                        } else if es {
                            "Reproducir"
                        } else {
                            "Play"
                        };
                        if ui.add(segment_button(play_lbl, self.playing, dark)).clicked() {
                            self.playing = !self.playing;
                        }
                        if ui
                            .add(segment_button(if es { "Bucle" } else { "Loop" }, self.looping, dark))
                            .clicked()
                        {
                            self.looping = !self.looping;
                        }

                        let max_idx = self.decoded_frames.len().saturating_sub(1);
                        let mut cur = self.current_frame.min(max_idx);
                        if ui
                            .add(egui::Slider::new(&mut cur, 0..=max_idx).text(if es { "Frame" } else { "Frame" }))
                            .changed()
                        {
                            self.current_frame = cur;
                            self.playing = false;
                        }

                        for spd in [0.5_f32, 1.0, 2.0] {
                            let active = (self.speed - spd).abs() < 0.05;
                            if ui.add(segment_button(&format!("{spd}x"), active, dark)).clicked() {
                                self.speed = spd;
                            }
                        }
                        if ui.add(segment_button(if es { "Ajustar" } else { "Fit" }, self.fit_to_view, dark)).clicked() {
                            self.fit_to_view = !self.fit_to_view;
                        }
                    });
                });
        }

        // Central video viewport
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(if dark { HL_WELL } else { LT_WELL }))
            .show_inside(ui, |ui| {
                if !self.decoded_frames.is_empty() {
                    let idx = self.current_frame.min(self.decoded_frames.len() - 1);
                    if let Some(tex) = self.ensure_frame_texture(ui.ctx(), idx) {
                        let avail = ui.available_size();
                        let tex_sz = tex.size_vec2();
                        let draw_sz = if self.fit_to_view {
                            let s = (avail.x / tex_sz.x.max(1.0))
                                .min(avail.y / tex_sz.y.max(1.0))
                                .min(4.0);
                            tex_sz * s
                        } else {
                            tex_sz * self.zoom
                        };
                        let (rect, resp) = ui.allocate_exact_size(avail, Sense::click());
                        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                        if resp.hovered() && scroll.abs() > 0.1 {
                            self.fit_to_view = false;
                            self.zoom = (self.zoom * if scroll > 0.0 { 1.12 } else { 0.89 }).clamp(0.1, 16.0);
                        }
                        let img_rect = Rect::from_center_size(rect.center(), draw_sz);
                        ui.painter().image(
                            tex.id(),
                            img_rect,
                            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                        return;
                    }
                }

                // Clean stream overview card when binary video cannot be natively decoded frame-by-frame without FFmpeg
                let avail = ui.available_size();
                ui.allocate_ui_with_layout(
                    avail,
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| {
                        ui.add_space((avail.y * 0.18).max(20.0));
                        egui::Frame::NONE
                            .fill(if dark { HL_PANEL } else { LT_PANEL })
                            .stroke(Stroke::new(1.0_f32, border_color(dark)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(22))
                            .show(ui, |ui| {
                                ui.set_max_width(480.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{}  •  {}",
                                            self.meta.container, self.meta.codec
                                        ))
                                        .strong()
                                        .size(16.0)
                                        .color(HL_ACCENT),
                                    );
                                    ui.add_space(6.0);
                                    let dim_str = if self.meta.width > 0 {
                                        format!(
                                            "{}×{}  •  {:.2} FPS  •  {}",
                                            self.meta.width,
                                            self.meta.height,
                                            self.meta.fps,
                                            format_duration_hms(self.meta.duration_secs)
                                        )
                                    } else {
                                        format_size(self.raw_bytes.len() as u64)
                                    };
                                    ui.label(egui::RichText::new(dim_str).size(13.0).color(text_primary(dark)));
                                    ui.add_space(10.0);

                                    let msg = if self.decode_job.is_some() {
                                        if es {
                                            "Decodificando fotogramas de video con FFmpeg..."
                                        } else {
                                            "Decoding video frames via FFmpeg..."
                                        }
                                    } else if let Some(ref note) = self.decode_note {
                                        note.as_str()
                                    } else if es {
                                        "Metadatos extraídos de forma nativa. Para reproducir fotogramas internos de Bink/H.264/VP9 dentro de TSedit, coloca ffmpeg.exe en el PATH o usa el reproductor externo."
                                    } else {
                                        "Container metadata parsed natively. To scrub Bink/H.264/VP9 frames directly inside TSedit, place ffmpeg.exe on PATH or open in your system player."
                                    };
                                    ui.label(egui::RichText::new(msg).size(11.5).color(text_muted(dark)));
                                    ui.add_space(14.0);
                                    ui.horizontal(|ui| {
                                        if ui
                                            .add(ruled_button(
                                                if es {
                                                    "Abrir en reproductor externo"
                                                } else {
                                                    "Open in System Player"
                                                },
                                                dark,
                                            ))
                                            .clicked()
                                        {
                                            if let Err(e) = open_in_external_player(entry_path, &self.raw_bytes) {
                                                self.last_error = Some(e);
                                            }
                                        }
                                        if ui
                                            .add(ruled_button(
                                                if es { "Extraer video..." } else { "Extract Video..." },
                                                dark,
                                            ))
                                            .clicked()
                                        {
                                            let fname = PathBuf::from(entry_path)
                                                .file_name()
                                                .and_then(|s| s.to_str())
                                                .unwrap_or("video.bik")
                                                .to_string();
                                            if let Some(dest) = rfd::FileDialog::new().set_file_name(&fname).save_file() {
                                                let _ = std::fs::write(dest, &self.raw_bytes);
                                            }
                                        }
                                    });
                                });
                            });
                    },
                );
            });
        let _ = (HL_OK, Vec2::ZERO);
    }
}

fn format_duration_hms(secs: f32) -> String {
    if secs <= 0.0 || !secs.is_finite() {
        return "0:00".into();
    }
    let total = secs.round() as u32;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn open_in_external_player(entry_path: &str, bytes: &[u8]) -> Result<(), String> {
    let fname = PathBuf::from(entry_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("tsedit_video.bik")
        .to_string();
    let dir = std::env::temp_dir().join("tsedit_video_preview");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let out = dir.join(fname);
    std::fs::write(&out, bytes).map_err(|e| e.to_string())?;
    open::that(&out).map_err(|e| e.to_string())
}

fn detect_ffmpeg_binary() -> Option<PathBuf> {
    static FFMPEG_PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
    FFMPEG_PATH
        .get_or_init(|| {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(parent) = exe.parent() {
                    for name in ["ffmpeg.exe", "ffmpeg"] {
                        let cand = parent.join(name);
                        if cand.is_file() {
                            return Some(cand);
                        }
                    }
                }
            }
            let probe = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
            let ok = Command::new(probe)
                .arg("-version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                Some(PathBuf::from(probe))
            } else {
                None
            }
        })
        .clone()
}

fn run_ffmpeg_frame_decode(
    ffmpeg_exe: &PathBuf,
    ext: &str,
    bytes: &[u8],
    target_fps: f32,
    job: &Arc<Mutex<DecodeJobState>>,
    ctx: &egui::Context,
) {
    let tmp_dir = std::env::temp_dir().join("tsedit_ffmpeg_decode");
    if std::fs::create_dir_all(&tmp_dir).is_err() {
        return;
    }
    let tmp_file = tmp_dir.join(format!("input.{ext}"));
    if std::fs::write(&tmp_file, bytes).is_err() {
        return;
    }

    let vf = format!("fps={target_fps:.2},scale='min(960,iw)':-2:flags=bilinear");
    let child = Command::new(ffmpeg_exe)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
        ])
        .arg(&tmp_file)
        .args([
            "-vf",
            &vf,
            "-frames:v",
            "240",
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();

    let Ok(mut proc) = child else {
        if let Ok(mut st) = job.lock() {
            st.finished = true;
        }
        return;
    };

    if let Some(mut stdout) = proc.stdout.take() {
        let mut all_pngs = Vec::new();
        let mut buf = [0u8; 65536];
        while let Ok(n) = stdout.read(&mut buf) {
            if n == 0 {
                break;
            }
            all_pngs.extend_from_slice(&buf[..n]);
            // Drain complete PNGs delimited by IEND chunk (`IEND` + 4 CRC bytes)
            let sig = b"\x89PNG\r\n\x1a\n";
            while let Some(start) = find_bytes(&all_pngs, sig) {
                if start > 0 {
                    all_pngs.drain(..start);
                }
                if let Some(iend_pos) = find_bytes(&all_pngs[8..], b"IEND") {
                    let frame_end = 8 + iend_pos + 8;
                    if all_pngs.len() >= frame_end {
                        let png_slice: Vec<u8> = all_pngs.drain(..frame_end).collect();
                        if let Ok(img) = image::load_from_memory_with_format(&png_slice, image::ImageFormat::Png) {
                            let rgba = img.to_rgba8();
                            if let Ok(mut st) = job.lock() {
                                st.used_ffmpeg = true;
                                st.frames.push(DecodedFrame {
                                    width: rgba.width(),
                                    height: rgba.height(),
                                    rgba: rgba.into_raw(),
                                });
                            }
                            ctx.request_repaint();
                        }
                        continue;
                    }
                }
                break;
            }
        }
    }
    let _ = proc.wait();
    let _ = std::fs::remove_file(&tmp_file);
    if let Ok(mut st) = job.lock() {
        st.finished = true;
    }
    ctx.request_repaint();
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

pub fn parse_video_metadata(path: &str, bytes: &[u8]) -> VideoMetadata {
    let mut meta = VideoMetadata {
        byte_len: bytes.len(),
        container: "Unknown".into(),
        codec: "Unknown".into(),
        ..Default::default()
    };
    if bytes.len() >= 40 && (&bytes[0..3] == b"BIK" || &bytes[0..3] == b"KB2") {
        parse_bink_header(bytes, &mut meta);
        return meta;
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"AVI " {
        parse_avi_header(bytes, &mut meta);
        return meta;
    }
    if bytes.len() >= 12 && (&bytes[4..8] == b"ftyp" || &bytes[4..8] == b"moov" || &bytes[4..8] == b"wide") {
        parse_isobmff_header(bytes, &mut meta);
        return meta;
    }
    if bytes.len() >= 4 && bytes[0..4] == [0x1A, 0x45, 0xDF, 0xA3] {
        parse_ebml_header(bytes, &mut meta);
        return meta;
    }
    let ext = PathBuf::from(path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_uppercase();
    meta.container = if ext.is_empty() { "Video".into() } else { ext };
    meta
}

fn u32_le(b: &[u8], off: usize) -> u32 {
    if off + 4 <= b.len() {
        u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
    } else {
        0
    }
}

fn u16_le(b: &[u8], off: usize) -> u16 {
    if off + 2 <= b.len() {
        u16::from_le_bytes([b[off], b[off + 1]])
    } else {
        0
    }
}

fn u32_be(b: &[u8], off: usize) -> u32 {
    if off + 4 <= b.len() {
        u32::from_be_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
    } else {
        0
    }
}

fn parse_bink_header(b: &[u8], meta: &mut VideoMetadata) {
    let ver_char = b[3] as char;
    let is_bink2 = &b[0..3] == b"KB2";
    meta.container = if is_bink2 {
        format!("Bink 2 (KB2{ver_char})")
    } else {
        format!("Bink Video (BIK{ver_char})")
    };
    meta.codec = if is_bink2 { "RAD Bink 2".into() } else { "RAD Bink 1".into() };
    meta.frame_count = u32_le(b, 8);
    meta.width = u32_le(b, 20);
    meta.height = u32_le(b, 24);
    let fps_num = u32_le(b, 28);
    let fps_den = u32_le(b, 32).max(1);
    meta.fps = fps_num as f32 / fps_den as f32;
    let flags = u32_le(b, 36);
    meta.has_alpha = (flags & 0x0010_0000) != 0;
    meta.audio_tracks = u32_le(b, 40).min(16) as usize;
    if meta.fps > 0.0 && meta.frame_count > 0 {
        meta.duration_secs = meta.frame_count as f32 / meta.fps;
        meta.bitrate_kbps = ((b.len() as f64 * 8.0 / meta.duration_secs as f64) / 1000.0) as u32;
    }

    let hdr_audio_off = if !is_bink2 && b[3] == b'k' { 48 } else { 44 };
    if meta.audio_tracks > 0 && b.len() >= hdr_audio_off + meta.audio_tracks * 12 {
        let flags_base = hdr_audio_off + meta.audio_tracks * 4;
        meta.audio_sample_rate = u16_le(b, flags_base) as u32;
        let a_flags = u16_le(b, flags_base + 2);
        meta.audio_channels = if (a_flags & 0x2000) != 0 { 2 } else { 1 };
        meta.audio_codec = if (a_flags & 0x1000) != 0 {
            "Bink Audio (RDFT)".into()
        } else {
            "Bink Audio (DCT)".into()
        };
    }
    meta.notes.push(format!("Video flags: 0x{flags:08X}"));
    if meta.has_alpha {
        meta.notes.push("Embedded alpha transparency plane present".into());
    }
}

fn parse_avi_header(b: &[u8], meta: &mut VideoMetadata) {
    meta.container = "AVI (RIFF)".into();
    let mut pos = 12usize;
    let mut in_vids = false;
    let mut in_auds = false;
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let size = u32_le(b, pos + 4) as usize;
        if id == b"LIST" && pos + 12 <= b.len() {
            let list_type = &b[pos + 8..pos + 12];
            if list_type == b"movi" {
                break;
            }
            pos += 12;
            continue;
        }
        let end = (pos + 8 + size).min(b.len());
        let data = &b[pos + 8..end];
        if id == b"avih" && data.len() >= 40 {
            let us_per_frame = u32_le(data, 0);
            meta.frame_count = u32_le(data, 16);
            meta.width = u32_le(data, 32);
            meta.height = u32_le(data, 36);
            if us_per_frame > 0 {
                meta.fps = 1_000_000.0 / us_per_frame as f32;
                if meta.frame_count > 0 {
                    meta.duration_secs = meta.frame_count as f32 / meta.fps;
                    meta.bitrate_kbps = ((b.len() as f64 * 8.0 / meta.duration_secs as f64) / 1000.0) as u32;
                }
            }
        } else if id == b"strh" && data.len() >= 32 {
            let fcc_type = &data[0..4];
            let fcc_handler = String::from_utf8_lossy(&data[4..8]).trim().to_string();
            if fcc_type == b"vids" {
                in_vids = true;
                in_auds = false;
                meta.codec = if fcc_handler.is_empty() { "DIB ".into() } else { fcc_handler };
                let scale = u32_le(data, 20);
                let rate = u32_le(data, 24);
                if scale > 0 && rate > 0 {
                    meta.fps = rate as f32 / scale as f32;
                }
                let length = u32_le(data, 32);
                if length > 0 && meta.frame_count == 0 {
                    meta.frame_count = length;
                }
            } else if fcc_type == b"auds" {
                in_vids = false;
                in_auds = true;
                meta.audio_tracks += 1;
            }
        } else if id == b"strf" {
            if in_vids && data.len() >= 20 {
                let comp = &data[16..20];
                if comp == [0, 0, 0, 0] && meta.codec == "Unknown" {
                    meta.codec = "BI_RGB (Uncompressed)".into();
                }
            } else if in_auds && data.len() >= 16 {
                let fmt_tag = u16_le(data, 0);
                meta.audio_channels = u16_le(data, 2);
                meta.audio_sample_rate = u32_le(data, 4);
                meta.audio_codec = match fmt_tag {
                    0x0001 => "PCM".into(),
                    0x0003 => "IEEE Float".into(),
                    0x0055 => "MP3".into(),
                    _ => format!("WaveTag 0x{fmt_tag:04X}"),
                };
            }
        }
        pos = pos + 8 + ((size + 1) & !1);
    }
}

fn extract_avi_video_chunks(b: &[u8], codec: &str) -> Vec<AviFrameChunk> {
    let lower_c = codec.to_ascii_lowercase();
    let is_mjpg = lower_c.contains("mjpg") || lower_c.contains("jpeg");
    let is_dib = lower_c.contains("dib") || lower_c.contains("rgb") || lower_c.trim().is_empty();
    if !is_mjpg && !is_dib {
        return Vec::new();
    }
    let Some(movi_pos) = find_bytes(b, b"movi") else {
        return Vec::new();
    };
    let mut chunks = Vec::new();
    let mut pos = movi_pos + 4;
    while pos + 8 <= b.len() && chunks.len() < 300 {
        let id = &b[pos..pos + 4];
        let size = u32_le(b, pos + 4) as usize;
        if id == b"idx1" {
            break;
        }
        if id == b"LIST" && pos + 12 <= b.len() {
            pos += 12;
            continue;
        }
        if (id.ends_with(b"dc") || id.ends_with(b"db")) && size > 0 && pos + 8 + size <= b.len() {
            chunks.push(AviFrameChunk {
                offset: pos + 8,
                len: size,
                is_dib: id.ends_with(b"db") || is_dib,
            });
        }
        pos = pos.saturating_add(8 + ((size + 1) & !1));
        if size > b.len() {
            break;
        }
    }
    chunks
}

fn decode_avi_chunk_rgba(b: &[u8], chunk: AviFrameChunk, width: u32, height: u32) -> Option<DecodedFrame> {
    let slice = b.get(chunk.offset..chunk.offset + chunk.len)?;
    if slice.len() >= 2 && slice[0] == 0xFF && slice[1] == 0xD8 {
        if let Ok(img) = image::load_from_memory_with_format(slice, image::ImageFormat::Jpeg) {
            let rgba = img.to_rgba8();
            return Some(DecodedFrame {
                width: rgba.width(),
                height: rgba.height(),
                rgba: rgba.into_raw(),
            });
        }
    }
    if chunk.is_dib && width > 0 && height > 0 {
        let px = (width as usize).saturating_mul(height as usize);
        if slice.len() == px * 3 {
            // BGR bottom-up DIB
            let mut rgba = vec![255u8; px * 4];
            for y in 0..height as usize {
                let sy = height as usize - 1 - y;
                for x in 0..width as usize {
                    let s = (sy * width as usize + x) * 3;
                    let d = (y * width as usize + x) * 4;
                    rgba[d] = slice[s + 2];
                    rgba[d + 1] = slice[s + 1];
                    rgba[d + 2] = slice[s];
                }
            }
            return Some(DecodedFrame { width, height, rgba });
        }
        if slice.len() == px * 4 {
            let mut rgba = vec![255u8; px * 4];
            for y in 0..height as usize {
                let sy = height as usize - 1 - y;
                for x in 0..width as usize {
                    let s = (sy * width as usize + x) * 4;
                    let d = (y * width as usize + x) * 4;
                    rgba[d] = slice[s + 2];
                    rgba[d + 1] = slice[s + 1];
                    rgba[d + 2] = slice[s];
                    rgba[d + 3] = slice[s + 3];
                }
            }
            return Some(DecodedFrame { width, height, rgba });
        }
    }
    None
}

fn parse_isobmff_header(b: &[u8], meta: &mut VideoMetadata) {
    meta.container = "MP4 / QuickTime (ISOBMFF)".into();
    walk_isobmff_boxes(b, meta, 0);
    if meta.duration_secs > 0.0 && b.len() > 0 {
        meta.bitrate_kbps = ((b.len() as f64 * 8.0 / meta.duration_secs as f64) / 1000.0) as u32;
    }
}

fn walk_isobmff_boxes(b: &[u8], meta: &mut VideoMetadata, depth: usize) {
    if depth > 6 {
        return;
    }
    let mut pos = 0usize;
    while pos + 8 <= b.len() {
        let size32 = u32_be(b, pos);
        let box_type = &b[pos + 4..pos + 8];
        let (hdr_len, box_len) = if size32 == 1 && pos + 16 <= b.len() {
            let sz64 = u64::from_be_bytes(b[pos + 8..pos + 16].try_into().unwrap_or([0; 8])) as usize;
            (16, sz64)
        } else if size32 == 0 {
            (8, b.len() - pos)
        } else {
            (8, size32 as usize)
        };
        if box_len < hdr_len || pos + box_len > b.len() {
            break;
        }
        let body = &b[pos + hdr_len..pos + box_len];
        match box_type {
            b"ftyp" if body.len() >= 4 => {
                let brand = String::from_utf8_lossy(&body[0..4]).trim().to_string();
                meta.container = if brand == "qt" {
                    "QuickTime (.mov)".into()
                } else {
                    format!("MP4 ({brand})")
                };
            }
            b"mvhd" if body.len() >= 20 => {
                let ver = body[0];
                if ver == 0 && body.len() >= 20 {
                    let timescale = u32_be(body, 12).max(1);
                    let duration = u32_be(body, 16);
                    meta.duration_secs = duration as f32 / timescale as f32;
                } else if ver == 1 && body.len() >= 32 {
                    let timescale = u32_be(body, 20).max(1);
                    let dur64 = u64::from_be_bytes(body[24..32].try_into().unwrap_or([0; 8]));
                    meta.duration_secs = dur64 as f32 / timescale as f32;
                }
            }
            b"tkhd" if body.len() >= 84 => {
                let ver = body[0];
                let dim_off = if ver == 1 && body.len() >= 96 { 88 } else { 76 };
                if body.len() >= dim_off + 8 {
                    let w = u32_be(body, dim_off) >> 16;
                    let h = u32_be(body, dim_off + 4) >> 16;
                    if w > 0 && h > 0 && meta.width == 0 {
                        meta.width = w;
                        meta.height = h;
                    }
                }
            }
            b"stsd" if body.len() >= 16 => {
                let fourcc = String::from_utf8_lossy(&body[12..16]).to_string();
                let mapped = match fourcc.as_str() {
                    "avc1" | "avc3" => "H.264 / AVC",
                    "hvc1" | "hev1" => "H.265 / HEVC",
                    "vp09" => "VP9",
                    "av01" => "AV1",
                    "mp4v" => "MPEG-4 Visual",
                    "mp4a" => "AAC Audio",
                    "Opus" => "Opus Audio",
                    other => other,
                };
                if matches!(fourcc.as_str(), "mp4a" | "Opus" | "ac-3" | "ec-3") {
                    meta.audio_tracks += 1;
                    if meta.audio_codec.is_empty() {
                        meta.audio_codec = mapped.to_string();
                    }
                } else if meta.codec == "Unknown" {
                    meta.codec = mapped.to_string();
                }
            }
            b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" => {
                walk_isobmff_boxes(body, meta, depth + 1);
            }
            _ => {}
        }
        pos += box_len;
    }
}

fn read_ebml_vint_id(b: &[u8], pos: usize) -> Option<(u32, usize)> {
    let first = *b.get(pos)?;
    let len = first.leading_zeros() as usize + 1;
    if len > 4 || pos + len > b.len() {
        return None;
    }
    let mut val = 0u32;
    for i in 0..len {
        val = (val << 8) | b[pos + i] as u32;
    }
    Some((val, len))
}

fn read_ebml_vint_size(b: &[u8], pos: usize) -> Option<(u64, usize)> {
    let first = *b.get(pos)?;
    let len = first.leading_zeros() as usize + 1;
    if len > 8 || pos + len > b.len() {
        return None;
    }
    let mask = (1u8 << (8 - len)) - 1;
    let mut val = (first & mask) as u64;
    for i in 1..len {
        val = (val << 8) | b[pos + i] as u64;
    }
    Some((val, len))
}

fn parse_ebml_header(b: &[u8], meta: &mut VideoMetadata) {
    meta.container = "WebM / Matroska".into();
    let mut timecode_scale: u64 = 1_000_000;
    walk_ebml(b, meta, &mut timecode_scale, 0);
    if meta.duration_secs > 0.0 && b.len() > 0 {
        meta.bitrate_kbps = ((b.len() as f64 * 8.0 / meta.duration_secs as f64) / 1000.0) as u32;
    }
}

fn walk_ebml(b: &[u8], meta: &mut VideoMetadata, tc_scale: &mut u64, depth: usize) {
    if depth > 6 {
        return;
    }
    let mut pos = 0usize;
    while pos < b.len() {
        let Some((id, id_len)) = read_ebml_vint_id(b, pos) else { break };
        let Some((sz, sz_len)) = read_ebml_vint_size(b, pos + id_len) else { break };
        let body_start = pos + id_len + sz_len;
        let body_len = if sz == u64::MAX || sz as usize > b.len().saturating_sub(body_start) {
            b.len().saturating_sub(body_start)
        } else {
            sz as usize
        };
        let body = &b[body_start..body_start + body_len];
        match id {
            0x4282 => {
                // DocType
                let dt = String::from_utf8_lossy(body).trim().to_string();
                if dt.eq_ignore_ascii_case("webm") {
                    meta.container = "WebM (EBML)".into();
                } else if !dt.is_empty() {
                    meta.container = format!("Matroska ({dt})");
                }
            }
            0x2AD7B1 => {
                // TimecodeScale
                let mut v = 0u64;
                for &x in body {
                    v = (v << 8) | x as u64;
                }
                if v > 0 {
                    *tc_scale = v;
                }
            }
            0x4489 => {
                // Duration float
                let raw_dur = if body.len() == 4 {
                    f32::from_be_bytes([body[0], body[1], body[2], body[3]]) as f64
                } else if body.len() == 8 {
                    f64::from_be_bytes(body.try_into().unwrap_or([0; 8]))
                } else {
                    0.0
                };
                if raw_dur > 0.0 {
                    meta.duration_secs = ((raw_dur * (*tc_scale as f64)) / 1_000_000_000.0) as f32;
                }
            }
            0x86 => {
                // CodecID
                let cid = String::from_utf8_lossy(body).trim().to_string();
                if cid.starts_with("V_") && meta.codec == "Unknown" {
                    meta.codec = cid;
                } else if cid.starts_with("A_") {
                    meta.audio_tracks += 1;
                    if meta.audio_codec.is_empty() {
                        meta.audio_codec = cid;
                    }
                }
            }
            0xB0 => {
                // PixelWidth
                let mut w = 0u32;
                for &x in body {
                    w = (w << 8) | x as u32;
                }
                if w > 0 {
                    meta.width = w;
                }
            }
            0xBA => {
                // PixelHeight
                let mut h = 0u32;
                for &x in body {
                    h = (h << 8) | x as u32;
                }
                if h > 0 {
                    meta.height = h;
                }
            }
            0xB5 => {
                // SamplingFrequency
                let sr = if body.len() == 4 {
                    f32::from_be_bytes([body[0], body[1], body[2], body[3]])
                } else if body.len() == 8 {
                    f64::from_be_bytes(body.try_into().unwrap_or([0; 8])) as f32
                } else {
                    0.0
                };
                if sr > 0.0 {
                    meta.audio_sample_rate = sr as u32;
                }
            }
            0x9F => {
                let mut ch = 0u16;
                for &x in body {
                    ch = (ch << 8) | x as u16;
                }
                if ch > 0 {
                    meta.audio_channels = ch;
                }
            }
            0x1A45DFA3 | 0x18538067 | 0x1549A966 | 0x1654AE6B | 0xAE | 0xE0 | 0xE1 => {
                walk_ebml(body, meta, tc_scale, depth + 1);
            }
            _ => {}
        }
        pos = body_start + body_len;
        if sz == 0 || sz == u64::MAX {
            break;
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_metadata_parser_handles_bink_and_mp4() {
        let mut bik = vec![0u8; 64];
        bik[0..4].copy_from_slice(b"BIKi");
        bik[8..12].copy_from_slice(&300u32.to_le_bytes());
        bik[20..24].copy_from_slice(&1280u32.to_le_bytes());
        bik[24..28].copy_from_slice(&720u32.to_le_bytes());
        bik[28..32].copy_from_slice(&30u32.to_le_bytes());
        bik[32..36].copy_from_slice(&1u32.to_le_bytes());
        bik[36..40].copy_from_slice(&0x0010_0000u32.to_le_bytes());
        bik[40..44].copy_from_slice(&1u32.to_le_bytes());
        bik[48..50].copy_from_slice(&44100u16.to_le_bytes());
        bik[50..52].copy_from_slice(&0x2000u16.to_le_bytes());

        let m = parse_video_metadata("intro.bik", &bik);
        assert!(m.container.contains("BIKi"));
        assert_eq!((m.width, m.height), (1280, 720));
        assert_eq!(m.frame_count, 300);
        assert!((m.fps - 30.0).abs() < 0.01);
        assert!(m.has_alpha);
        assert_eq!(m.audio_tracks, 1);
        assert_eq!(m.audio_sample_rate, 44100);
        assert_eq!(m.audio_channels, 2);

        // Synthetic MP4 ftyp + mvhd
        let mut mvhd2 = vec![0u8; 28];
        mvhd2[0..4].copy_from_slice(&28u32.to_be_bytes());
        mvhd2[4..8].copy_from_slice(b"mvhd");
        mvhd2[20..24].copy_from_slice(&1000u32.to_be_bytes()); // timescale = body[12..16]
        mvhd2[24..28].copy_from_slice(&5000u32.to_be_bytes()); // duration = body[16..20] = 5s
        let mut mp4_full = Vec::new();
        mp4_full.extend_from_slice(&16u32.to_be_bytes());
        mp4_full.extend_from_slice(b"ftypmp42\0\0\0\0");
        mp4_full.extend_from_slice(&(8 + mvhd2.len() as u32).to_be_bytes());
        mp4_full.extend_from_slice(b"moov");
        mp4_full.extend_from_slice(&mvhd2);

        let m2 = parse_video_metadata("clip.mp4", &mp4_full);
        assert!(m2.container.contains("MP4"));
        assert!((m2.duration_secs - 5.0).abs() < 0.01);
    }
}
