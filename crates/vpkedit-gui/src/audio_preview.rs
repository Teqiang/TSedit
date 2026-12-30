use crate::i18n::tr;
use crate::options::AppLanguage;
use crate::theme::{
    accent_color, border_color, ruled_button, safe_side_panel_max_width,
    segment_button, slite_bar, text_muted, text_primary, text_secondary, HL_ACCENT, HL_BAD,
    HL_OK, HL_PANEL, HL_WELL, LT_PANEL, LT_WELL,
};
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, Vec2};
use rodio::{Decoder, OutputStream, Sink};
use std::io::Cursor;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

const WAVE_BINS: usize = 220;

enum AudioCmd {
    Load(Vec<u8>),
    Play,
    Pause,
    Stop,
    Seek(f32),
    SetVolume(f32),
    SetSpeed(f32),
    SetLoop(bool),
}

#[derive(Default, Clone)]
struct SharedPlayback {
    is_playing: bool,
    position_secs: f32,
    duration_secs: f32,
    error: Option<String>,
}

#[derive(Default, Clone)]
struct AudioChannelWave {
    /// `(peak, rms)` per bin in `0.0..=1.0`.
    bins: Vec<(f32, f32)>,
}

#[derive(Default, Clone)]
struct WavMetaInfo {
    format_tag: String,
    bits_per_sample: Option<u16>,
    cue_points: Vec<(u32, u32)>,
    sampler_loop: Option<(u32, u32)>,
    info_tags: Vec<(String, String)>,
}

#[derive(Default, Clone)]
struct AudioAnalysis {
    channel_waves: Vec<AudioChannelWave>,
    sample_rate: u32,
    channels: usize,
    duration_secs: f32,
    total_frames: usize,
    byte_len: usize,
    bitrate_kbps: u32,
    peak_linear: f32,
    peak_dbfs: f32,
    rms_dbfs: f32,
    crest_db: f32,
    zero_cross_hz: f32,
    clipped: bool,
    wav_meta: WavMetaInfo,
}

pub struct AudioPreview {
    tx: Sender<AudioCmd>,
    shared: Arc<Mutex<SharedPlayback>>,
    analysis: AudioAnalysis,
    codec_name: String,
    file_name: String,
    volume: f32,
    speed: f32,
    looping: bool,
    show_properties: bool,
    rectified_wave: bool,
    live_peak_hold: f32,
}

impl AudioPreview {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<AudioCmd>();
        let shared = Arc::new(Mutex::new(SharedPlayback::default()));
        let shared_thread = Arc::clone(&shared);

        std::thread::spawn(move || {
            let output = OutputStream::try_default().ok();
            let mut sink: Option<Sink> = None;
            let mut loaded_bytes: Option<Vec<u8>> = None;
            let mut vol = 0.85f32;
            let mut speed = 1.0f32;
            let mut looping = false;

            loop {
                match rx.recv_timeout(Duration::from_millis(32)) {
                    Ok(cmd) => match cmd {
                        AudioCmd::Load(bytes) => {
                            if let Some(ref s) = sink {
                                s.stop();
                            }
                            sink = None;
                            loaded_bytes = Some(bytes.clone());
                            if let Some((_, ref handle)) = output {
                                match Sink::try_new(handle) {
                                    Ok(new_sink) => {
                                        new_sink.set_volume(vol);
                                        new_sink.set_speed(speed);
                                        if let Ok(dec) = Decoder::new(Cursor::new(bytes)) {
                                            new_sink.append(dec);
                                            new_sink.pause();
                                            sink = Some(new_sink);
                                            if let Ok(mut st) = shared_thread.lock() {
                                                st.is_playing = false;
                                                st.position_secs = 0.0;
                                                st.error = None;
                                            }
                                        } else if let Ok(mut st) = shared_thread.lock() {
                                            st.error = Some("Unsupported audio codec for playback".into());
                                        }
                                    }
                                    Err(e) => {
                                        if let Ok(mut st) = shared_thread.lock() {
                                            st.error = Some(format!("Audio device error: {e}"));
                                        }
                                    }
                                }
                            } else if let Ok(mut st) = shared_thread.lock() {
                                st.error = Some("No audio output device available".into());
                            }
                        }
                        AudioCmd::Play => {
                            if let Some(ref s) = sink {
                                if s.empty() {
                                    if let Some(ref bytes) = loaded_bytes {
                                        if let Ok(dec) = Decoder::new(Cursor::new(bytes.clone())) {
                                            s.append(dec);
                                        }
                                    }
                                }
                                s.set_speed(speed);
                                s.play();
                                if let Ok(mut st) = shared_thread.lock() {
                                    st.is_playing = true;
                                }
                            }
                        }
                        AudioCmd::Pause => {
                            if let Some(ref s) = sink {
                                s.pause();
                                if let Ok(mut st) = shared_thread.lock() {
                                    st.is_playing = false;
                                }
                            }
                        }
                        AudioCmd::Stop => {
                            if let Some(ref s) = sink {
                                s.stop();
                            }
                            sink = None;
                            if let (Some((_, ref handle)), Some(ref bytes)) = (&output, &loaded_bytes) {
                                if let Ok(new_sink) = Sink::try_new(handle) {
                                    new_sink.set_volume(vol);
                                    new_sink.set_speed(speed);
                                    if let Ok(dec) = Decoder::new(Cursor::new(bytes.clone())) {
                                        new_sink.append(dec);
                                        new_sink.pause();
                                        sink = Some(new_sink);
                                    }
                                }
                            }
                            if let Ok(mut st) = shared_thread.lock() {
                                st.is_playing = false;
                                st.position_secs = 0.0;
                            }
                        }
                        AudioCmd::Seek(secs) => {
                            if let Some(ref s) = sink {
                                let target = Duration::from_secs_f32(secs.max(0.0));
                                if s.try_seek(target).is_err() {
                                    if let (Some((_, ref handle)), Some(ref bytes)) = (&output, &loaded_bytes) {
                                        let was_playing = !s.is_paused();
                                        s.stop();
                                        if let Ok(ns) = Sink::try_new(handle) {
                                            ns.set_volume(vol);
                                            ns.set_speed(speed);
                                            if let Ok(dec) = Decoder::new(Cursor::new(bytes.clone())) {
                                                ns.append(dec);
                                                let _ = ns.try_seek(target);
                                                if !was_playing {
                                                    ns.pause();
                                                }
                                                sink = Some(ns);
                                            }
                                        }
                                    }
                                }
                                if let Ok(mut st) = shared_thread.lock() {
                                    st.position_secs = secs.max(0.0);
                                }
                            }
                        }
                        AudioCmd::SetVolume(v) => {
                            vol = v.clamp(0.0, 1.5);
                            if let Some(ref s) = sink {
                                s.set_volume(vol);
                            }
                        }
                        AudioCmd::SetSpeed(sp) => {
                            speed = sp.clamp(0.25, 4.0);
                            if let Some(ref s) = sink {
                                s.set_speed(speed);
                            }
                        }
                        AudioCmd::SetLoop(lp) => {
                            looping = lp;
                        }
                    },
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }

                if let Some(ref s) = sink {
                    let is_empty = s.empty();
                    let playing_now = shared_thread.lock().map(|g| g.is_playing).unwrap_or(false);
                    if is_empty && playing_now {
                        if looping {
                            if let Some(ref bytes) = loaded_bytes {
                                if let Ok(dec) = Decoder::new(Cursor::new(bytes.clone())) {
                                    s.append(dec);
                                    s.set_speed(speed);
                                    s.play();
                                    if let Ok(mut st) = shared_thread.lock() {
                                        st.position_secs = 0.0;
                                    }
                                }
                            }
                        } else if let Ok(mut st) = shared_thread.lock() {
                            st.is_playing = false;
                            st.position_secs = st.duration_secs;
                        }
                    } else if playing_now {
                        if let Ok(mut st) = shared_thread.lock() {
                            st.position_secs = s.get_pos().as_secs_f32();
                        }
                    }
                }
            }
        });

        Self {
            tx,
            shared,
            analysis: AudioAnalysis::default(),
            codec_name: String::new(),
            file_name: String::new(),
            volume: 0.85,
            speed: 1.0,
            looping: false,
            show_properties: true,
            rectified_wave: false,
            live_peak_hold: -70.0,
        }
    }

    pub fn load(&mut self, path: &str, bytes: Vec<u8>) {
        self.file_name = path.to_string();
        let ext = std::path::Path::new(path)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        self.codec_name = ext.to_uppercase();
        self.live_peak_hold = -70.0;
        self.analysis = analyze_audio(&bytes, &ext);

        if let Ok(mut st) = self.shared.lock() {
            st.duration_secs = self.analysis.duration_secs;
            st.position_secs = 0.0;
            st.is_playing = false;
            st.error = None;
        }
        let _ = self.tx.send(AudioCmd::Load(bytes));
        let _ = self.tx.send(AudioCmd::SetLoop(self.looping));
        let _ = self.tx.send(AudioCmd::SetSpeed(self.speed));
    }

    pub fn stop(&self) {
        let _ = self.tx.send(AudioCmd::Stop);
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, lang: AppLanguage, icons: &crate::icons::IconAtlas, entry_path: &str) {
        let s = tr(lang);
        let es = lang.resolve() == AppLanguage::Spanish;
        let dark = ui.visuals().dark_mode;
        let st = self.shared.lock().map(|g| g.clone()).unwrap_or_default();
        if st.is_playing {
            ui.ctx().request_repaint_after(Duration::from_millis(28));
        }

        if ui.input(|i| i.key_pressed(egui::Key::Space)) && !ui.ctx().wants_keyboard_input() {
            if st.is_playing {
                let _ = self.tx.send(AudioCmd::Pause);
            } else {
                let _ = self.tx.send(AudioCmd::Play);
            }
        }

        let badge_path = if entry_path.is_empty() { self.file_name.as_str() } else { entry_path };
        let badge_name = badge_path.rsplit('/').next().unwrap_or(badge_path);

        slite_bar(ui, "audio_slite_toolbar", dark, Some((icons, badge_path, false, badge_name)), |ui| {
            let (pp_rect, pp_resp) = ui.allocate_exact_size(Vec2::new(34.0, 24.0), Sense::click());
            let acc = accent_color(dark);
            let bg = if pp_resp.hovered() {
                if dark { Color32::from_rgb(54, 58, 64) } else { Color32::from_rgb(232, 236, 244) }
            } else if dark {
                HL_WELL
            } else {
                LT_WELL
            };
            ui.painter().rect_filled(pp_rect, CornerRadius::same(4), bg);
            ui.painter().rect_stroke(
                pp_rect,
                CornerRadius::same(4),
                Stroke::new(1.1_f32, acc),
                egui::StrokeKind::Inside,
            );
            let pc = pp_rect.center();
            if st.is_playing {
                ui.painter().rect_filled(
                    Rect::from_min_max(pc + Vec2::new(-4.5, -5.0), pc + Vec2::new(-1.5, 5.0)),
                    CornerRadius::same(1),
                    acc,
                );
                ui.painter().rect_filled(
                    Rect::from_min_max(pc + Vec2::new(1.5, -5.0), pc + Vec2::new(4.5, 5.0)),
                    CornerRadius::same(1),
                    acc,
                );
                if pp_resp.clicked() {
                    let _ = self.tx.send(AudioCmd::Pause);
                }
                pp_resp.on_hover_text(s.audio_pause);
            } else {
                ui.painter().add(egui::Shape::convex_polygon(
                    vec![
                        pc + Vec2::new(-3.8, -5.5),
                        pc + Vec2::new(5.8, 0.0),
                        pc + Vec2::new(-3.8, 5.5),
                    ],
                    acc,
                    Stroke::NONE,
                ));
                if pp_resp.clicked() {
                    let _ = self.tx.send(AudioCmd::Play);
                }
                pp_resp.on_hover_text(s.audio_play);
            }

            if ui.add(ruled_button(s.audio_stop, dark)).clicked() {
                let _ = self.tx.send(AudioCmd::Stop);
            }
            if ui
                .add(segment_button(
                    if es { "Bucle" } else { "Loop" },
                    self.looping,
                    dark,
                ))
                .clicked()
            {
                self.looping = !self.looping;
                let _ = self.tx.send(AudioCmd::SetLoop(self.looping));
            }
            if ui
                .add(segment_button(
                    if es { "Rectificada" } else { "Rectified" },
                    self.rectified_wave,
                    dark,
                ))
                .clicked()
            {
                self.rectified_wave = !self.rectified_wave;
            }

            ui.separator();
            ui.label(
                egui::RichText::new(format!(
                    "{} / {}",
                    format_time(st.position_secs),
                    format_time(self.analysis.duration_secs)
                ))
                .font(egui::FontId::monospace(11.5))
                .color(text_primary(dark)),
            );

            ui.separator();
            let prev_sp = self.speed;
            egui::ComboBox::from_id_salt("audio_speed_combo")
                .selected_text(format!("{:.2}x", self.speed))
                .width(68.0)
                .show_ui(ui, |ui| {
                    for sp in [0.5f32, 0.75, 1.0, 1.25, 1.5, 2.0] {
                        ui.selectable_value(&mut self.speed, sp, format!("{sp:.2}x"));
                    }
                });
            if (self.speed - prev_sp).abs() > 0.001 {
                let _ = self.tx.send(AudioCmd::SetSpeed(self.speed));
            }

            ui.label(egui::RichText::new(format!("{}:", s.audio_volume)).size(11.5).color(text_secondary(dark)));
            if ui
                .add(egui::Slider::new(&mut self.volume, 0.0..=1.0).show_value(false))
                .changed()
            {
                let _ = self.tx.send(AudioCmd::SetVolume(self.volume));
            }

            ui.separator();
            if ui
                .add(segment_button(s.prop_btn, self.show_properties, dark))
                .clicked()
            {
                self.show_properties = !self.show_properties;
            }
        });

        ui.add_space(4.0);

        if self.show_properties {
            egui::SidePanel::right("audio_props_panel")
                .resizable(true)
                .default_width(305.0)
                .min_width(245.0)
                .max_width(safe_side_panel_max_width(ui.ctx(), 245.0, 0.42, 460.0))
                .frame(
                    egui::Frame::NONE
                        .fill(if dark { HL_PANEL } else { LT_PANEL })
                        .stroke(Stroke::new(1.0_f32, border_color(dark)))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::same(10)),
                )
                .show_inside(ui, |ui| {
                    self.render_properties_panel(ui, dark, es, &st);
                });
        }

        // Main center visualizer canvas
        let progress = if self.analysis.duration_secs > 0.001 {
            (st.position_secs / self.analysis.duration_secs).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cur_bin = ((progress * (WAVE_BINS.saturating_sub(1)) as f32).round() as usize).min(WAVE_BINS.saturating_sub(1));
        let (inst_peak, inst_rms) = if st.is_playing {
            let mut pk = 0.0f32;
            let mut rm = 0.0f32;
            for ch in &self.analysis.channel_waves {
                if let Some(&(p, r)) = ch.bins.get(cur_bin) {
                    pk = pk.max(p);
                    rm = rm.max(r);
                }
            }
            let db = linear_to_db(pk * self.volume);
            self.live_peak_hold = self.live_peak_hold.max(db);
            (db, linear_to_db(rm * self.volume))
        } else {
            self.live_peak_hold = (self.live_peak_hold - 0.6).max(-70.0);
            (-70.0, -70.0)
        };

        egui::ScrollArea::vertical().id_salt("audio_main_scroll").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    let fname = std::path::Path::new(&self.file_name)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&self.file_name);
                    ui.label(egui::RichText::new(fname).strong().size(15.0).color(text_primary(dark)));
                    ui.label(
                        egui::RichText::new(format!(
                            "{} · {} Hz · {} {} · {} · ~{} kbps",
                            if self.analysis.wav_meta.format_tag.is_empty() {
                                self.codec_name.as_str()
                            } else {
                                self.analysis.wav_meta.format_tag.as_str()
                            },
                            self.analysis.sample_rate,
                            self.analysis.channels,
                            s.audio_channels,
                            format_time_ms(self.analysis.duration_secs),
                            self.analysis.bitrate_kbps
                        ))
                        .font(egui::FontId::monospace(11.5))
                        .color(text_secondary(dark)),
                    );
                });
            });

            if let Some(ref err) = st.error {
                ui.add_space(4.0);
                ui.colored_label(HL_BAD, err);
            }

            ui.add_space(10.0);

            // Multi-channel Soundcraft-style Peak + RMS waveform display
            let avail_w = (ui.available_width() - 16.0).max(240.0);
            let ch_cnt = self.analysis.channel_waves.len().max(1);
            let wave_h = if ch_cnt >= 2 { 220.0 } else { 170.0 };
            let (rect, response) = ui.allocate_exact_size(Vec2::new(avail_w, wave_h), Sense::click_and_drag());
            let painter = ui.painter_at(rect);

            let bg_canvas = Color32::from_rgb(24, 26, 28);
            painter.rect_filled(rect, CornerRadius::same(4), bg_canvas);
            painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, border_color(dark)), egui::StrokeKind::Inside);

            // Ruler / dB guide ticks
            let inner = rect.shrink2(Vec2::new(10.0, 8.0));
            let lane_h = inner.height() / ch_cnt as f32;
            let acc = accent_color(dark);
            let acc_rms = Color32::from_rgb(255, 198, 128);
            let dim_peak = Color32::from_rgb(78, 86, 98);
            let dim_rms = Color32::from_rgb(104, 114, 128);

            for (ci, cw) in self.analysis.channel_waves.iter().enumerate() {
                let band = Rect::from_min_max(
                    Pos2::new(inner.left(), inner.top() + ci as f32 * lane_h),
                    Pos2::new(inner.right(), inner.top() + (ci + 1) as f32 * lane_h - if ch_cnt > 1 { 4.0 } else { 0.0 }),
                );
                painter.rect_filled(band, CornerRadius::same(2), Color32::from_rgb(29, 31, 34));
                let cy = band.center().y;
                let max_amp = band.height() * 0.45;

                // Zero line
                painter.line_segment(
                    [Pos2::new(band.left(), cy), Pos2::new(band.right(), cy)],
                    Stroke::new(1.0_f32, Color32::from_rgb(48, 52, 58)),
                );

                let n = cw.bins.len().max(1);
                let bw = band.width() / n as f32;
                for (bi, &(pk, rms)) in cw.bins.iter().enumerate() {
                    let frac = bi as f32 / n as f32;
                    let played = frac <= progress;
                    let x0 = band.left() + bi as f32 * bw;
                    let x1 = (x0 + (bw - 1.0).max(1.2)).min(band.right());
                    let hp = (pk * max_amp).max(1.5);
                    let hr = (rms * max_amp).max(1.0);
                    let (p_rect, r_rect) = if self.rectified_wave {
                        let b = band.bottom() - 2.0;
                        (
                            Rect::from_min_max(Pos2::new(x0, b - hp * 1.9), Pos2::new(x1, b)),
                            Rect::from_min_max(Pos2::new(x0, b - hr * 1.9), Pos2::new(x1, b)),
                        )
                    } else {
                        (
                            Rect::from_min_max(Pos2::new(x0, cy - hp), Pos2::new(x1, cy + hp)),
                            Rect::from_min_max(Pos2::new(x0, cy - hr), Pos2::new(x1, cy + hr)),
                        )
                    };
                    painter.rect_filled(p_rect, CornerRadius::ZERO, if played { acc } else { dim_peak });
                    painter.rect_filled(r_rect, CornerRadius::ZERO, if played { acc_rms } else { dim_rms });
                }

                // Channel label badge
                let ch_lbl = if ch_cnt == 2 {
                    if ci == 0 { "L" } else { "R" }
                } else if ch_cnt == 1 {
                    "M"
                } else {
                    "CH"
                };
                painter.text(
                    Pos2::new(band.left() + 6.0, band.top() + 5.0),
                    egui::Align2::LEFT_TOP,
                    ch_lbl,
                    egui::FontId::monospace(10.0),
                    HL_ACCENT,
                );
            }

            // Cue point markers (Source Engine WAV loop/cue markers)
            if self.analysis.total_frames > 0 {
                for &(cid, sample_off) in &self.analysis.wav_meta.cue_points {
                    let frac = (sample_off as f32 / self.analysis.total_frames as f32).clamp(0.0, 1.0);
                    let cx = inner.left() + inner.width() * frac;
                    painter.line_segment(
                        [Pos2::new(cx, inner.top()), Pos2::new(cx, inner.bottom())],
                        Stroke::new(1.0_f32, HL_OK),
                    );
                    painter.text(
                        Pos2::new(cx + 3.0, inner.top() + 3.0),
                        egui::Align2::LEFT_TOP,
                        format!("Cue #{cid}"),
                        egui::FontId::monospace(9.5),
                        HL_OK,
                    );
                }
            }

            // Playhead line
            let playhead_x = inner.left() + inner.width() * progress;
            painter.line_segment(
                [Pos2::new(playhead_x, rect.top() + 4.0), Pos2::new(playhead_x, rect.bottom() - 4.0)],
                Stroke::new(1.6_f32, Color32::WHITE),
            );

            if let Some(hover_pos) = response.hover_pos() {
                if inner.contains(hover_pos) && self.analysis.duration_secs > 0.0 {
                    let rel = ((hover_pos.x - inner.left()) / inner.width()).clamp(0.0, 1.0);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    egui::show_tooltip_text(
                        ui.ctx(),
                        ui.layer_id(),
                        egui::Id::new("audio_seek_tip"),
                        format_time_ms(rel * self.analysis.duration_secs),
                    );
                }
            }
            if (response.clicked() || response.dragged()) && self.analysis.duration_secs > 0.0 {
                if let Some(pos) = response.interact_pointer_pos() {
                    let rel = ((pos.x - inner.left()) / inner.width()).clamp(0.0, 1.0);
                    let _ = self.tx.send(AudioCmd::Seek(rel * self.analysis.duration_secs));
                }
            }

            ui.add_space(10.0);

            // Live DAW Peak/RMS dBFS Meter Bar (Soundcraft meter style)
            egui::Frame::NONE
                .fill(if dark { HL_PANEL } else { LT_PANEL })
                .stroke(Stroke::new(1.0_f32, border_color(dark)))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_max_width(avail_w);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(if es { "MEDIDOR DE NIVEL (dBFS)" } else { "LEVEL METER (dBFS)" })
                                .strong()
                                .size(11.0)
                                .color(text_secondary(dark)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "Peak: {:.1} dB  |  RMS: {:.1} dB  |  Hold: {:.1} dB",
                                    inst_peak, inst_rms, self.live_peak_hold
                                ))
                                .font(egui::FontId::monospace(11.0))
                                .color(if inst_peak > -1.0 { HL_BAD } else { text_primary(dark) }),
                            );
                        });
                    });
                    ui.add_space(5.0);
                    let (mrect, _) = ui.allocate_exact_size(Vec2::new((avail_w - 20.0).max(160.0), 16.0), Sense::hover());
                    let mp = ui.painter_at(mrect);
                    mp.rect_filled(mrect, CornerRadius::same(2), Color32::from_rgb(20, 22, 24));
                    let db_to_norm = |db: f32| ((db + 60.0) / 60.0).clamp(0.0, 1.0);
                    let pk_f = db_to_norm(inst_peak);
                    let rm_f = db_to_norm(inst_rms);
                    let hold_f = db_to_norm(self.live_peak_hold);

                    let w_pk = mrect.width() * pk_f;
                    if w_pk > 1.0 {
                        let fill_c = if inst_peak > -2.0 {
                            HL_BAD
                        } else if inst_peak > -12.0 {
                            HL_ACCENT
                        } else {
                            HL_OK
                        };
                        mp.rect_filled(
                            Rect::from_min_max(mrect.left_top(), Pos2::new(mrect.left() + w_pk, mrect.bottom())),
                            CornerRadius::same(2),
                            fill_c,
                        );
                    }
                    let w_rm = mrect.width() * rm_f;
                    if w_rm > 1.0 {
                        mp.rect_filled(
                            Rect::from_min_max(
                                Pos2::new(mrect.left(), mrect.top() + 3.0),
                                Pos2::new(mrect.left() + w_rm, mrect.bottom() - 3.0),
                            ),
                            CornerRadius::ZERO,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 95),
                        );
                    }
                    if hold_f > 0.01 {
                        let hx = mrect.left() + mrect.width() * hold_f;
                        mp.line_segment(
                            [Pos2::new(hx, mrect.top()), Pos2::new(hx, mrect.bottom())],
                            Stroke::new(2.0_f32, Color32::WHITE),
                        );
                    }
                });
        });
    }

    fn render_properties_panel(&self, ui: &mut egui::Ui, dark: bool, es: bool, st: &SharedPlayback) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(if es { "Propiedades de Audio" } else { "Audio Properties" })
                    .strong()
                    .size(13.0)
                    .color(accent_color(dark)),
            );
        });
        ui.separator();

        egui::ScrollArea::vertical().id_salt("audio_props_scroll").show(ui, |ui| {
            let section = |ui: &mut egui::Ui, title: &str, body: &dyn Fn(&mut egui::Ui)| {
                egui::Frame::NONE
                    .fill(if dark { HL_WELL } else { LT_WELL })
                    .stroke(Stroke::new(1.0_f32, border_color(dark)))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(title).strong().size(10.5).color(text_secondary(dark)));
                        ui.add_space(4.0);
                        body(ui);
                    });
                ui.add_space(6.0);
            };

            let row = |ui: &mut egui::Ui, k: &str, v: String| {
                ui.label(egui::RichText::new(k).size(11.0).color(text_muted(dark)));
                ui.label(egui::RichText::new(v).monospace().size(11.0).color(text_primary(dark)));
                ui.end_row();
            };

            section(ui, if es { "FORMATO Y ARCHIVO" } else { "FORMAT & FILE" }, &|ui| {
                egui::Grid::new("aud_fmt_grid").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                    row(ui, if es { "Codec:" } else { "Codec:" }, self.codec_name.clone());
                    if !self.analysis.wav_meta.format_tag.is_empty() {
                        row(ui, "WAV:", self.analysis.wav_meta.format_tag.clone());
                    }
                    if let Some(bits) = self.analysis.wav_meta.bits_per_sample {
                        row(ui, if es { "Profundidad:" } else { "Bit Depth:" }, format!("{bits}-bit"));
                    }
                    row(ui, if es { "Frecuencia:" } else { "Sample Rate:" }, format!("{} Hz", self.analysis.sample_rate));
                    row(
                        ui,
                        if es { "Canales:" } else { "Channels:" },
                        match self.analysis.channels {
                            1 => "1 (Mono)".into(),
                            2 => "2 (Stereo)".into(),
                            n => format!("{n} ch"),
                        },
                    );
                    row(ui, if es { "Duración:" } else { "Duration:" }, format_time_ms(self.analysis.duration_secs));
                    row(ui, if es { "Muestras:" } else { "Frames:" }, self.analysis.total_frames.to_string());
                    row(ui, "Bitrate:", format!("{} kbps", self.analysis.bitrate_kbps));
                    row(ui, if es { "Tamaño:" } else { "File Size:" }, fmt_bytes(self.analysis.byte_len));
                });
            });

            section(ui, if es { "ANÁLISIS DE DINÁMICA" } else { "DYNAMICS & SIGNAL" }, &|ui| {
                egui::Grid::new("aud_dyn_grid").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                    row(ui, "Peak:", format!("{:.2} dBFS ({:.1}%)", self.analysis.peak_dbfs, self.analysis.peak_linear * 100.0));
                    row(ui, "RMS:", format!("{:.2} dBFS", self.analysis.rms_dbfs));
                    row(ui, "Crest Factor:", format!("{:.2} dB", self.analysis.crest_db));
                    row(ui, "Zero-Cross:", format!("{:.0} Hz", self.analysis.zero_cross_hz));
                    row(
                        ui,
                        if es { "Saturación:" } else { "Clipping:" },
                        if self.analysis.clipped { "Clipped (>=0 dBFS)".into() } else { "Clean (<0 dBFS)".into() },
                    );
                    row(
                        ui,
                        if es { "Estado:" } else { "State:" },
                        if st.is_playing {
                            if es { "Reproduciendo" } else { "Playing" }
                        } else if es {
                            "Detenido / Pausa"
                        } else {
                            "Paused / Stopped"
                        }
                        .to_string(),
                    );
                });
            });

            let has_wav_chunks = !self.analysis.wav_meta.cue_points.is_empty()
                || self.analysis.wav_meta.sampler_loop.is_some()
                || !self.analysis.wav_meta.info_tags.is_empty();
            if has_wav_chunks {
                section(ui, "SOURCE / RIFF METADATA", &|ui| {
                    egui::Grid::new("aud_riff_grid").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                        for &(cid, sample_pos) in &self.analysis.wav_meta.cue_points {
                            let t = sample_pos as f32 / self.analysis.sample_rate.max(1) as f32;
                            row(ui, &format!("Cue #{cid}:"), format!("sample {sample_pos} ({:.3}s)", t));
                        }
                        if let Some((ls, le)) = self.analysis.wav_meta.sampler_loop {
                            row(ui, "Loop Region:", format!("{ls} -> {le} samples"));
                        }
                        for (k, v) in &self.analysis.wav_meta.info_tags {
                            row(ui, k, v.clone());
                        }
                    });
                });
            }
        });
    }
}

fn linear_to_db(v: f32) -> f32 {
    if v <= 1e-4 {
        -70.0
    } else {
        (20.0 * v.log10()).clamp(-70.0, 6.0)
    }
}

fn format_time(secs: f32) -> String {
    let total = secs.max(0.0) as u32;
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn format_time_ms(secs: f32) -> String {
    let s = secs.max(0.0);
    let mins = (s as u32) / 60;
    let rem = s - (mins as f32) * 60.0;
    format!("{mins:02}:{rem:05.2}")
}

fn fmt_bytes(b: usize) -> String {
    if b >= 1024 * 1024 {
        format!("{:.2} MB ({b} B)", b as f64 / (1024.0 * 1024.0))
    } else if b >= 1024 {
        format!("{:.1} KB ({b} B)", b as f64 / 1024.0)
    } else {
        format!("{b} B")
    }
}

fn parse_wav_metadata(bytes: &[u8]) -> WavMetaInfo {
    let mut meta = WavMetaInfo::default();
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return meta;
    }
    let mut pos = 12usize;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]]) as usize;
        let data_start = pos + 8;
        let data_end = data_start.saturating_add(size).min(bytes.len());
        let chunk = &bytes[data_start..data_end];
        match id {
            b"fmt " if chunk.len() >= 16 => {
                let tag = u16::from_le_bytes([chunk[0], chunk[1]]);
                let bits = u16::from_le_bytes([chunk[14], chunk[15]]);
                meta.bits_per_sample = Some(bits);
                meta.format_tag = match tag {
                    1 => "PCM Integer".into(),
                    2 => "Microsoft ADPCM".into(),
                    3 => "IEEE Float".into(),
                    17 => "IMA ADPCM".into(),
                    _ => format!("Tag 0x{tag:04X}"),
                };
            }
            b"cue " if chunk.len() >= 4 => {
                let cnt = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]).min(64) as usize;
                for i in 0..cnt {
                    let off = 4 + i * 24;
                    if off + 24 > chunk.len() {
                        break;
                    }
                    let cid = u32::from_le_bytes([chunk[off], chunk[off + 1], chunk[off + 2], chunk[off + 3]]);
                    let samp = u32::from_le_bytes([chunk[off + 20], chunk[off + 21], chunk[off + 22], chunk[off + 23]]);
                    meta.cue_points.push((cid, samp));
                }
            }
            b"smpl" if chunk.len() >= 60 => {
                let nloops = u32::from_le_bytes([chunk[28], chunk[29], chunk[30], chunk[31]]);
                if nloops > 0 {
                    let s = u32::from_le_bytes([chunk[44], chunk[45], chunk[46], chunk[47]]);
                    let e = u32::from_le_bytes([chunk[48], chunk[49], chunk[50], chunk[51]]);
                    meta.sampler_loop = Some((s, e));
                }
            }
            b"LIST" if chunk.len() >= 4 && &chunk[0..4] == b"INFO" => {
                let mut lp = 4usize;
                while lp + 8 <= chunk.len() {
                    let tag = String::from_utf8_lossy(&chunk[lp..lp + 4]).into_owned();
                    let lsz = u32::from_le_bytes([chunk[lp + 4], chunk[lp + 5], chunk[lp + 6], chunk[lp + 7]]) as usize;
                    let ds = lp + 8;
                    let de = ds.saturating_add(lsz).min(chunk.len());
                    let val = String::from_utf8_lossy(&chunk[ds..de]).trim_end_matches('\0').trim().to_string();
                    if !val.is_empty() && meta.info_tags.len() < 16 {
                        meta.info_tags.push((tag, val));
                    }
                    lp = ds.saturating_add(lsz + (lsz & 1));
                }
            }
            _ => {}
        }
        pos = data_start.saturating_add(size + (size & 1));
    }
    meta
}

fn analyze_audio(bytes: &[u8], ext: &str) -> AudioAnalysis {
    let wav_meta = if ext == "wav" {
        parse_wav_metadata(bytes)
    } else {
        WavMetaInfo::default()
    };
    let mut hint = Hint::new();
    if !ext.is_empty() {
        hint.with_extension(ext);
    }
    let mss = MediaSourceStream::new(Box::new(Cursor::new(bytes.to_vec())), Default::default());
    let Ok(probed) = symphonia::default::get_probe().format(
        &hint,
        mss,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    ) else {
        return AudioAnalysis {
            channel_waves: vec![AudioChannelWave { bins: vec![(0.05, 0.03); WAVE_BINS] }],
            sample_rate: 44100,
            channels: 2,
            byte_len: bytes.len(),
            wav_meta,
            ..Default::default()
        };
    };

    let mut format = probed.format;
    let Some(track) = format.default_track() else {
        return AudioAnalysis {
            channel_waves: vec![AudioChannelWave { bins: vec![(0.05, 0.03); WAVE_BINS] }],
            sample_rate: 44100,
            channels: 2,
            byte_len: bytes.len(),
            wav_meta,
            ..Default::default()
        };
    };
    let sr = track.codec_params.sample_rate.unwrap_or(44100);
    let ch = track.codec_params.channels.map(|c| c.count()).unwrap_or(2).clamp(1, 8);
    let track_id = track.id;

    let Ok(mut decoder) = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()) else {
        return AudioAnalysis {
            channel_waves: vec![AudioChannelWave { bins: vec![(0.05, 0.03); WAVE_BINS] }],
            sample_rate: sr,
            channels: ch,
            byte_len: bytes.len(),
            wav_meta,
            ..Default::default()
        };
    };

    let disp_ch = ch.min(2);
    let mut ch_samples: Vec<Vec<f32>> = vec![Vec::new(); disp_ch];
    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    let mut total_frames = 0usize;
    let mut peak_linear = 0.0f32;
    let mut sum_sq = 0.0f64;
    let mut total_samp = 0u64;
    let mut zc_count = 0usize;
    let mut prev_mono = 0.0f32;
    let mut clipped = false;

    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != track_id {
            continue;
        }
        let Ok(decoded) = decoder.decode(&packet) else {
            continue;
        };
        let spec = *decoded.spec();
        let frames = decoded.frames();
        total_frames += frames;

        let buf = sample_buf.get_or_insert_with(|| SampleBuffer::new(decoded.capacity() as u64, spec));
        if buf.capacity() < decoded.capacity() {
            *buf = SampleBuffer::new(decoded.capacity() as u64, spec);
        }
        buf.copy_interleaved_ref(decoded);
        let data = buf.samples();
        let c_cnt = spec.channels.count().max(1);
        for frame in data.chunks(c_cnt) {
            let mut mono = 0.0f32;
            for ci in 0..disp_ch {
                let v = frame.get(ci).copied().unwrap_or(0.0);
                let av = v.abs();
                if av > peak_linear {
                    peak_linear = av;
                }
                if av >= 0.999 {
                    clipped = true;
                }
                sum_sq += f64::from(v) * f64::from(v);
                total_samp += 1;
                ch_samples[ci].push(v);
                mono += v;
            }
            mono /= disp_ch as f32;
            if (prev_mono < 0.0 && mono >= 0.0) || (prev_mono >= 0.0 && mono < 0.0) {
                zc_count += 1;
            }
            prev_mono = mono;
        }
        if total_frames > sr as usize * 600 {
            break;
        }
    }

    let duration_secs = total_frames as f32 / sr.max(1) as f32;
    let bitrate_kbps = if duration_secs > 0.01 {
        ((bytes.len() as f32 * 8.0) / duration_secs / 1000.0).round() as u32
    } else {
        0
    };
    let rms_lin = if total_samp > 0 {
        (sum_sq / total_samp as f64).sqrt() as f32
    } else {
        0.0
    };
    let peak_dbfs = linear_to_db(peak_linear);
    let rms_dbfs = linear_to_db(rms_lin);
    let crest_db = (peak_dbfs - rms_dbfs).max(0.0);
    let zero_cross_hz = if duration_secs > 0.001 {
        (zc_count as f32 * 0.5) / duration_secs
    } else {
        0.0
    };

    let mut channel_waves = Vec::with_capacity(disp_ch);
    for samples in ch_samples {
        let mut bins = vec![(0.03f32, 0.02f32); WAVE_BINS];
        if !samples.is_empty() {
            let step = (samples.len() / WAVE_BINS).max(1);
            for (i, slot) in bins.iter_mut().enumerate() {
                let start = i * step;
                if start >= samples.len() {
                    break;
                }
                let end = ((i + 1) * step).min(samples.len());
                let slice = &samples[start..end];
                let mut mx = 0.0f32;
                let mut sq = 0.0f64;
                for &v in slice {
                    let av = v.abs();
                    if av > mx {
                        mx = av;
                    }
                    sq += f64::from(v) * f64::from(v);
                }
                let r = (sq / slice.len().max(1) as f64).sqrt() as f32;
                *slot = (mx.clamp(0.02, 1.0), r.clamp(0.015, mx.clamp(0.02, 1.0)));
            }
        }
        channel_waves.push(AudioChannelWave { bins });
    }

    AudioAnalysis {
        channel_waves,
        sample_rate: sr,
        channels: ch,
        duration_secs,
        total_frames,
        byte_len: bytes.len(),
        bitrate_kbps,
        peak_linear,
        peak_dbfs,
        rms_dbfs,
        crest_db,
        zero_cross_hz,
        clipped,
        wav_meta,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn wav_riff_metadata_and_waveform_analysis_work() {
        let mut wav = Vec::new();
        let mut body = Vec::new();
        // fmt chunk (16 bytes: PCM, mono, 22050 Hz, 16-bit)
        body.extend_from_slice(b"fmt ");
        body.extend_from_slice(&16u32.to_le_bytes());
        body.extend_from_slice(&1u16.to_le_bytes());
        body.extend_from_slice(&1u16.to_le_bytes());
        body.extend_from_slice(&22050u32.to_le_bytes());
        body.extend_from_slice(&(22050u32 * 2).to_le_bytes());
        body.extend_from_slice(&2u16.to_le_bytes());
        body.extend_from_slice(&16u16.to_le_bytes());
        // data chunk (2205 samples = 0.1s sine wave)
        let samples = 2205usize;
        body.extend_from_slice(b"data");
        body.extend_from_slice(&((samples * 2) as u32).to_le_bytes());
        for i in 0..samples {
            let s = ((i as f32 * 0.12).sin() * 16000.0) as i16;
            body.extend_from_slice(&s.to_le_bytes());
        }
        // cue chunk (1 point at sample 1024)
        body.extend_from_slice(b"cue ");
        body.extend_from_slice(&28u32.to_le_bytes());
        body.extend_from_slice(&1u32.to_le_bytes());
        body.extend_from_slice(&7u32.to_le_bytes());
        body.extend_from_slice(&1024u32.to_le_bytes());
        body.extend_from_slice(b"data");
        body.extend_from_slice(&0u32.to_le_bytes());
        body.extend_from_slice(&0u32.to_le_bytes());
        body.extend_from_slice(&1024u32.to_le_bytes());

        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&((4 + body.len()) as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(&body);

        let a = super::analyze_audio(&wav, "wav");
        assert_eq!(a.sample_rate, 22050);
        assert_eq!(a.channels, 1);
        assert_eq!(a.channel_waves.len(), 1);
        assert_eq!(a.wav_meta.bits_per_sample, Some(16));
        assert_eq!(a.wav_meta.cue_points, vec![(7, 1024)]);
        assert!(a.peak_linear > 0.3 && a.peak_linear < 0.6);
    }
}
