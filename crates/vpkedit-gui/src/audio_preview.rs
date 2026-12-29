use crate::i18n::tr;
use crate::options::AppLanguage;
use crate::theme::{accent_color, border_color, ruled_button, slite_bar, text_muted, text_secondary, HL_BAD, HL_PANEL, LT_PANEL};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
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

enum AudioCmd {
    Load(Vec<u8>),
    Play,
    Pause,
    Stop,
    Seek(f32),
    SetVolume(f32),
}

#[derive(Default, Clone)]
struct SharedPlayback {
    is_playing: bool,
    position_secs: f32,
    duration_secs: f32,
    _volume: f32,
    error: Option<String>,
}

pub struct AudioPreview {
    tx: Sender<AudioCmd>,
    shared: Arc<Mutex<SharedPlayback>>,
    peaks: Vec<f32>,
    sample_rate: u32,
    channels: usize,
    codec_name: String,
    file_name: String,
    duration_secs: f32,
    volume: f32,
}

impl AudioPreview {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<AudioCmd>();
        let shared = Arc::new(Mutex::new(SharedPlayback {
            _volume: 0.85,
            ..Default::default()
        }));
        let shared_thread = Arc::clone(&shared);

        std::thread::spawn(move || {
            let output = OutputStream::try_default().ok();
            let mut sink: Option<Sink> = None;
            let mut loaded_bytes: Option<Vec<u8>> = None;
            let mut vol = 0.85f32;

            loop {
                match rx.recv_timeout(Duration::from_millis(40)) {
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
                                    // Re-create sink & seek fallback
                                    if let (Some((_, ref handle)), Some(ref bytes)) = (&output, &loaded_bytes) {
                                        let was_playing = !s.is_paused();
                                        s.stop();
                                        if let Ok(ns) = Sink::try_new(handle) {
                                            ns.set_volume(vol);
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
                    },
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }

                if let Some(ref s) = sink {
                    if let Ok(mut st) = shared_thread.lock() {
                        if s.empty() && st.is_playing {
                            st.is_playing = false;
                            st.position_secs = st.duration_secs;
                        } else if st.is_playing {
                            st.position_secs = s.get_pos().as_secs_f32();
                        }
                    }
                }
            }
        });

        Self {
            tx,
            shared,
            peaks: Vec::new(),
            sample_rate: 44100,
            channels: 2,
            codec_name: String::new(),
            file_name: String::new(),
            duration_secs: 0.0,
            volume: 0.85,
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

        let (peaks, sr, ch, dur) = analyze_waveform(&bytes, &ext);
        self.peaks = peaks;
        self.sample_rate = sr;
        self.channels = ch;
        self.duration_secs = dur;

        if let Ok(mut st) = self.shared.lock() {
            st.duration_secs = dur;
            st.position_secs = 0.0;
            st.is_playing = false;
            st.error = None;
        }
        let _ = self.tx.send(AudioCmd::Load(bytes));
    }

    pub fn stop(&self) {
        let _ = self.tx.send(AudioCmd::Stop);
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, lang: AppLanguage, icons: &crate::icons::IconAtlas, entry_path: &str) {
        let s = tr(lang);
        let dark = ui.visuals().dark_mode;
        let st = self.shared.lock().map(|g| g.clone()).unwrap_or_default();
        if st.is_playing {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }

        // Space shortcut toggles play/pause
        if ui.input(|i| i.key_pressed(egui::Key::Space)) && !ui.ctx().wants_keyboard_input() {
            if st.is_playing {
                let _ = self.tx.send(AudioCmd::Pause);
            } else {
                let _ = self.tx.send(AudioCmd::Play);
            }
        }

        ui.vertical_centered(|ui| {
            ui.add_space(20.0);
            ui.label(egui::RichText::new(s.audio_title).size(12.0).color(text_muted(dark)));
            ui.add_space(2.0);
            ui.heading(
                std::path::Path::new(&self.file_name)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&self.file_name),
            );
            ui.label(
                egui::RichText::new(format!(
                    "{}  |  {} Hz  |  {} {}  |  {}",
                    self.codec_name,
                    self.sample_rate,
                    self.channels,
                    s.audio_channels,
                    format_time(self.duration_secs)
                ))
                .font(egui::FontId::monospace(12.0))
                .color(text_secondary(dark)),
            );

            if let Some(ref err) = st.error {
                ui.add_space(6.0);
                ui.colored_label(HL_BAD, err);
            }

            ui.add_space(18.0);

            // Hallmark instrument waveform analyzer & scrubber
            let avail_w = (ui.available_width() - 48.0).clamp(240.0, 920.0);
            let wave_size = Vec2::new(avail_w, 160.0);
            let (rect, response) = ui.allocate_exact_size(wave_size, Sense::click_and_drag());
            let painter = ui.painter_at(rect);

            painter.rect_filled(
                rect,
                CornerRadius::same(4),
                crate::theme::STUDIO_GRAY_BG,
            );
            painter.rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0_f32, border_color(dark)),
                egui::StrokeKind::Inside,
            );

            let progress = if self.duration_secs > 0.001 {
                (st.position_secs / self.duration_secs).clamp(0.0, 1.0)
            } else {
                0.0
            };

            if !self.peaks.is_empty() {
                let bar_count = self.peaks.len();
                let bar_w = (rect.width() - 24.0) / bar_count as f32;
                let cy = rect.center().y;
                let max_h = rect.height() * 0.42;
                let active_col = accent_color(dark);
                let inactive = if dark { HL_PANEL } else { LT_PANEL };

                for (i, &amp) in self.peaks.iter().enumerate() {
                    let frac = i as f32 / bar_count as f32;
                    let x = rect.left() + 12.0 + i as f32 * bar_w;
                    let h = (amp * max_h).max(2.0);
                    let color = if frac <= progress { active_col } else { inactive };
                    painter.rect_filled(
                        Rect::from_min_max(
                            Pos2::new(x, cy - h),
                            Pos2::new((x + (bar_w - 1.5).max(1.5)).min(rect.right() - 12.0), cy + h),
                        ),
                        CornerRadius::same(1),
                        color,
                    );
                }
            }

            let playhead_x = rect.left() + 12.0 + (rect.width() - 24.0) * progress;
            painter.line_segment(
                [Pos2::new(playhead_x, rect.top() + 6.0), Pos2::new(playhead_x, rect.bottom() - 6.0)],
                Stroke::new(1.5_f32, if dark { Color32::from_rgb(239, 241, 245) } else { Color32::from_rgb(27, 34, 48) }),
            );

            if (response.clicked() || response.dragged()) && self.duration_secs > 0.0 {
                if let Some(pos) = response.interact_pointer_pos() {
                    let rel = ((pos.x - (rect.left() + 12.0)) / (rect.width() - 24.0)).clamp(0.0, 1.0);
                    let _ = self.tx.send(AudioCmd::Seek(rel * self.duration_secs));
                }
            }

            ui.add_space(12.0);
            let badge_path = if entry_path.is_empty() { self.file_name.as_str() } else { entry_path };
            let badge_name = badge_path.rsplit('/').next().unwrap_or(badge_path);
            slite_bar(ui, "audio_slite_toolbar", dark, Some((icons, badge_path, false, badge_name)), |ui| {
                let (pp_rect, pp_resp) = ui.allocate_exact_size(egui::vec2(38.0, 28.0), egui::Sense::click());
                let acc = accent_color(dark);
                let pp_fill = if pp_resp.hovered() {
                    Color32::from_rgb(
                        acc.r().saturating_add(18),
                        acc.g().saturating_add(18),
                        acc.b().saturating_add(18),
                    )
                } else {
                    acc
                };
                ui.painter().rect_filled(pp_rect, CornerRadius::same(6), pp_fill);
                let pc = pp_rect.center();
                let icon_col = Color32::from_rgb(18, 20, 26);
                if st.is_playing {
                    ui.painter().rect_filled(
                        Rect::from_min_max(pc + egui::vec2(-5.0, -5.5), pc + egui::vec2(-1.6, 5.5)),
                        CornerRadius::same(1),
                        icon_col,
                    );
                    ui.painter().rect_filled(
                        Rect::from_min_max(pc + egui::vec2(1.6, -5.5), pc + egui::vec2(5.0, 5.5)),
                        CornerRadius::same(1),
                        icon_col,
                    );
                    if pp_resp.clicked() {
                        let _ = self.tx.send(AudioCmd::Pause);
                    }
                    pp_resp.on_hover_text(s.audio_pause);
                } else {
                    ui.painter().add(egui::Shape::convex_polygon(
                        vec![
                            pc + egui::vec2(-4.2, -6.0),
                            pc + egui::vec2(6.4, 0.0),
                            pc + egui::vec2(-4.2, 6.0),
                        ],
                        icon_col,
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

                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(format!(
                        "{} / {}",
                        format_time(st.position_secs),
                        format_time(self.duration_secs)
                    ))
                    .font(egui::FontId::monospace(12.0))
                    .color(text_secondary(dark)),
                );

                ui.separator();
                ui.label(format!("{}:", s.audio_volume));
                if ui
                    .add(egui::Slider::new(&mut self.volume, 0.0..=1.0).show_value(false))
                    .changed()
                {
                    let _ = self.tx.send(AudioCmd::SetVolume(self.volume));
                }
            });
        });
    }
}

fn format_time(secs: f32) -> String {
    let total = secs.max(0.0) as u32;
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn analyze_waveform(bytes: &[u8], ext: &str) -> (Vec<f32>, u32, usize, f32) {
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
        return (vec![0.05; 160], 44100, 2, 0.0);
    };

    let mut format = probed.format;
    let Some(track) = format.default_track() else {
        return (vec![0.05; 160], 44100, 2, 0.0);
    };
    let sr = track.codec_params.sample_rate.unwrap_or(44100);
    let ch = track.codec_params.channels.map(|c| c.count()).unwrap_or(2);
    let track_id = track.id;

    let Ok(mut decoder) = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()) else {
        return (vec![0.05; 160], sr, ch, 0.0);
    };

    let mut samples_mono = Vec::new();
    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    let mut total_frames = 0usize;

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
            let peak = frame.iter().fold(0.0f32, |m, &s| m.max(s.abs()));
            samples_mono.push(peak);
        }
        if total_frames > sr as usize * 600 {
            break;
        }
    }

    let duration = total_frames as f32 / sr.max(1) as f32;
    let num_bars = 160usize;
    let mut peaks = vec![0.05f32; num_bars];
    if !samples_mono.is_empty() {
        let step = (samples_mono.len() / num_bars).max(1);
        for (i, bar) in peaks.iter_mut().enumerate() {
            let start = i * step;
            if start >= samples_mono.len() {
                break;
            }
            let end = ((i + 1) * step).min(samples_mono.len());
            let max_v = samples_mono[start..end].iter().copied().fold(0.0f32, f32::max);
            *bar = max_v.clamp(0.03, 1.0);
        }
    }
    (peaks, sr, ch, duration)
}
