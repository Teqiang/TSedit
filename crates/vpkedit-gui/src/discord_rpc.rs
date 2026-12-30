use serde_json::{json, Value};
#[cfg(windows)]
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const DEFAULT_DISCORD_APP_ID: &str = "1586968710504255623";
const LEGACY_PLACEHOLDER_APP_ID: &str = "1324501928374650912";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscordRpcStatus {
    Disabled,
    WaitingForDiscord,
    InvalidClientId(String),
    Connected(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PresenceState {
    enabled: bool,
    passive_identity: bool,
    client_id: String,
    details: String,
    state: String,
}

pub struct DiscordRpcClient {
    tx: Sender<PresenceState>,
    status: Arc<Mutex<DiscordRpcStatus>>,
    username: Arc<Mutex<Option<String>>>,
}

impl DiscordRpcClient {
    pub fn start(enabled: bool, passive_identity: bool, client_id: String) -> Self {
        let (tx, rx) = mpsc::channel::<PresenceState>();
        let initial_status = if enabled || passive_identity {
            DiscordRpcStatus::WaitingForDiscord
        } else {
            DiscordRpcStatus::Disabled
        };
        let status = Arc::new(Mutex::new(initial_status));
        let username = Arc::new(Mutex::new(None));
        let status_bg = Arc::clone(&status);
        let username_bg = Arc::clone(&username);

        let initial = PresenceState {
            enabled,
            passive_identity,
            client_id: normalize_client_id(&client_id),
            details: "Analizando o editando el archivo:".to_string(),
            state: "En el menú de inicio".to_string(),
        };
        let _ = tx.send(initial);

        std::thread::spawn(move || worker_loop(rx, status_bg, username_bg));

        Self { tx, status, username }
    }

    pub fn update(&self, enabled: bool, passive_identity: bool, client_id: &str, details: &str, state: &str) {
        let _ = self.tx.send(PresenceState {
            enabled,
            passive_identity,
            client_id: normalize_client_id(client_id),
            details: details.to_string(),
            state: state.to_string(),
        });
    }

    pub fn connected_username(&self) -> Option<String> {
        self.username.lock().ok().and_then(|u| u.clone())
    }

    pub fn status(&self) -> DiscordRpcStatus {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or(DiscordRpcStatus::WaitingForDiscord)
    }
}

fn set_status(slot: &Arc<Mutex<DiscordRpcStatus>>, next: DiscordRpcStatus) {
    if let Ok(mut guard) = slot.lock() {
        *guard = next;
    }
}

fn normalize_client_id(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit()) || t == LEGACY_PLACEHOLDER_APP_ID {
        DEFAULT_DISCORD_APP_ID.to_string()
    } else {
        t.to_string()
    }
}

pub fn encode_ipc_frame(opcode: u32, payload: &Value) -> Vec<u8> {
    let body = serde_json::to_vec(payload).unwrap_or_default();
    let mut buf = Vec::with_capacity(8 + body.len());
    buf.extend_from_slice(&opcode.to_le_bytes());
    buf.extend_from_slice(&(body.len() as u32).to_le_bytes());
    buf.extend_from_slice(&body);
    buf
}

pub fn parse_ipc_handshake_reply(op: u32, body: &[u8]) -> Result<String, String> {
    let val: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    if op == 2 {
        let code = val.get("code").and_then(|c| c.as_i64()).unwrap_or(4000);
        let msg = val
            .get("message")
            .and_then(|m| m.as_str())
            .unwrap_or("Invalid Client ID");
        return Err(format!("Discord IPC {code}: {msg}"));
    }
    if val.get("evt").and_then(|v| v.as_str()) == Some("ERROR") {
        let msg = val
            .pointer("/data/message")
            .and_then(|m| m.as_str())
            .unwrap_or("IPC Error");
        return Err(msg.to_string());
    }
    let username = val
        .pointer("/data/user/username")
        .or_else(|| val.pointer("/data/user/global_name"))
        .and_then(|u| u.as_str())
        .unwrap_or("Discord")
        .to_string();
    Ok(username)
}

pub fn build_set_activity_payload(
    pid: u32,
    start_epoch: u64,
    details: &str,
    state: &str,
    nonce: u64,
) -> Value {
    let safe_details = truncate_rpc_field(details, 127);
    let safe_state = truncate_rpc_field(state, 127);
    json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": pid,
            "activity": {
                "details": safe_details,
                "state": safe_state,
                "timestamps": {
                    "start": start_epoch
                },
                "assets": {
                    "large_image": "tsedit",
                    "large_text": "TSedit"
                },
                "buttons": [
                    {
                        "label": "Discord TSedit",
                        "url": "https://discord.com/invite/vTC7KCt3BD"
                    }
                ],
                "instance": false
            }
        },
        "nonce": format!("tsedit-{nonce}")
    })
}

fn truncate_rpc_field(s: &str, max_bytes: usize) -> String {
    let trimmed = s.trim();
    if trimmed.len() <= max_bytes {
        return trimmed.to_string();
    }
    let mut end = 0usize;
    for (idx, ch) in trimmed.char_indices() {
        let next = idx + ch.len_utf8();
        if next + 3 > max_bytes {
            break;
        }
        end = next;
    }
    format!("{}...", &trimmed[..end])
}

#[cfg(windows)]
fn pipe_bytes_available(file: &File) -> Option<usize> {
    use std::os::windows::io::AsRawHandle;

    #[link(name = "kernel32")]
    extern "system" {
        fn PeekNamedPipe(
            hNamedPipe: *mut std::ffi::c_void,
            lpBuffer: *mut u8,
            nBufferSize: u32,
            lpBytesRead: *mut u32,
            lpTotalBytesAvail: *mut u32,
            lpBytesLeftThisMessage: *mut u32,
        ) -> i32;
    }

    let handle = file.as_raw_handle();
    let mut avail: u32 = 0;
    let ok = unsafe {
        PeekNamedPipe(
            handle,
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            &mut avail,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        None
    } else {
        Some(avail as usize)
    }
}

#[cfg(windows)]
fn read_ipc_frame_timeout(pipe: &mut File, timeout: Duration) -> Result<(u32, Vec<u8>), String> {
    let deadline = Instant::now() + timeout;
    loop {
        match pipe_bytes_available(pipe) {
            None => return Err("Pipe closed by Discord".into()),
            Some(n) if n >= 8 => break,
            Some(_) => {
                if Instant::now() >= deadline {
                    return Err("Discord IPC read timeout".into());
                }
                std::thread::sleep(Duration::from_millis(12));
            }
        }
    }
    let mut hdr = [0u8; 8];
    pipe.read_exact(&mut hdr)
        .map_err(|e| format!("IPC header read failed: {e}"))?;
    let op = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
    let body_len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
    if body_len > 262_144 {
        return Err("Discord IPC oversized frame".into());
    }
    let mut body = vec![0u8; body_len];
    if body_len > 0 {
        pipe.read_exact(&mut body)
            .map_err(|e| format!("IPC body read failed: {e}"))?;
    }
    Ok((op, body))
}

#[cfg(windows)]
enum ConnectResult {
    Ready(File, String),
    InvalidClient(String),
    NotRunning,
}

#[cfg(windows)]
fn connect_discord_pipe(client_id: &str) -> ConnectResult {
    for idx in 0..10 {
        let path = format!(r"\\.\pipe\discord-ipc-{idx}");
        if let Ok(mut pipe) = OpenOptions::new().read(true).write(true).open(&path) {
            let handshake = json!({
                "v": 1,
                "client_id": client_id,
            });
            let frame = encode_ipc_frame(0, &handshake);
            if pipe.write_all(&frame).is_ok() {
                if let Ok((op, body)) = read_ipc_frame_timeout(&mut pipe, Duration::from_millis(1500)) {
                    match parse_ipc_handshake_reply(op, &body) {
                        Ok(user) => return ConnectResult::Ready(pipe, user),
                        Err(msg) => return ConnectResult::InvalidClient(msg),
                    }
                }
            }
        }
    }
    ConnectResult::NotRunning
}

#[cfg(not(windows))]
enum IpcStream {
    #[cfg(unix)]
    Unix(std::os::unix::net::UnixStream),
}

#[cfg(not(windows))]
impl Read for IpcStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            #[cfg(unix)]
            Self::Unix(s) => s.read(buf),
        }
    }
}

#[cfg(not(windows))]
impl Write for IpcStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            #[cfg(unix)]
            Self::Unix(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            #[cfg(unix)]
            Self::Unix(s) => s.flush(),
        }
    }
}

#[cfg(not(windows))]
enum ConnectResult {
    Ready(IpcStream, String),
    InvalidClient(String),
    NotRunning,
}

#[cfg(unix)]
fn connect_discord_pipe(client_id: &str) -> ConnectResult {
    use std::os::unix::net::UnixStream;
    let mut dirs = Vec::new();
    if let Ok(xdg) = std::env::var("XDG_RUNTIME_DIR") {
        dirs.push(xdg.clone());
        dirs.push(format!("{xdg}/app/com.discordapp.Discord"));
        dirs.push(format!("{xdg}/snap.discord"));
    }
    if let Ok(tmp) = std::env::var("TMPDIR") {
        dirs.push(tmp);
    }
    dirs.push("/tmp".to_string());

    for dir in dirs {
        for idx in 0..10 {
            let path = format!("{}/discord-ipc-{idx}", dir.trim_end_matches('/'));
            if let Ok(stream) = UnixStream::connect(&path) {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));
                let mut ipc = IpcStream::Unix(stream);
                let handshake = json!({
                    "v": 1,
                    "client_id": client_id,
                });
                let frame = encode_ipc_frame(0, &handshake);
                if ipc.write_all(&frame).is_ok() {
                    if let Ok((op, body)) = read_ipc_frame_timeout(&mut ipc, Duration::from_millis(1500)) {
                        match parse_ipc_handshake_reply(op, &body) {
                            Ok(user) => return ConnectResult::Ready(ipc, user),
                            Err(msg) => return ConnectResult::InvalidClient(msg),
                        }
                    }
                }
            }
        }
    }
    ConnectResult::NotRunning
}

#[cfg(not(any(windows, unix)))]
fn connect_discord_pipe(_client_id: &str) -> ConnectResult {
    ConnectResult::NotRunning
}

#[cfg(not(windows))]
fn read_ipc_frame_timeout(pipe: &mut IpcStream, timeout: Duration) -> Result<(u32, Vec<u8>), String> {
    match pipe {
        #[cfg(unix)]
        IpcStream::Unix(s) => {
            let _ = s.set_read_timeout(Some(timeout));
        }
    }
    let mut hdr = [0u8; 8];
    pipe.read_exact(&mut hdr)
        .map_err(|e| format!("IPC header read failed: {e}"))?;
    let op = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
    let body_len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
    if body_len > 262_144 {
        return Err("Discord IPC oversized frame".into());
    }
    let mut body = vec![0u8; body_len];
    if body_len > 0 {
        pipe.read_exact(&mut body)
            .map_err(|e| format!("IPC body read failed: {e}"))?;
    }
    Ok((op, body))
}

fn worker_loop(
    rx: Receiver<PresenceState>,
    status: Arc<Mutex<DiscordRpcStatus>>,
    username_slot: Arc<Mutex<Option<String>>>,
) {
    let mut current = match rx.recv() {
        Ok(s) => s,
        Err(_) => return,
    };
    let start_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let pid = std::process::id();
    let mut pipe: Option<(File, String)> = None;
    let mut connected_client_id = String::new();
    let mut dirty = true;
    let mut was_publishing_activity = false;
    let mut nonce: u64 = 1;

    loop {
        while let Ok(next) = rx.try_recv() {
            if next != current {
                current = next;
                dirty = true;
            }
        }

        if !current.enabled && !current.passive_identity {
            if let Some((mut p, _)) = pipe.take() {
                if was_publishing_activity {
                    let clear = json!({
                        "cmd": "SET_ACTIVITY",
                        "args": { "pid": pid },
                        "nonce": format!("tsedit-clear-{nonce}"),
                    });
                    nonce = nonce.wrapping_add(1);
                    let _ = p.write_all(&encode_ipc_frame(1, &clear));
                }
            }
            was_publishing_activity = false;
            connected_client_id.clear();
            if let Ok(mut g) = username_slot.lock() {
                *g = None;
            }
            set_status(&status, DiscordRpcStatus::Disabled);
            match rx.recv() {
                Ok(next) => {
                    current = next;
                    dirty = true;
                    continue;
                }
                Err(_) => return,
            }
        }

        if pipe.is_some() && connected_client_id != current.client_id {
            pipe = None;
        }

        if pipe.is_none() {
            match connect_discord_pipe(&current.client_id) {
                ConnectResult::Ready(new_pipe, user) => {
                    connected_client_id = current.client_id.clone();
                    dirty = true;
                    if let Ok(mut g) = username_slot.lock() {
                        *g = Some(user.clone());
                    }
                    set_status(&status, DiscordRpcStatus::Connected(user.clone()));
                    pipe = Some((new_pipe, user));
                }
                ConnectResult::InvalidClient(msg) => {
                    set_status(&status, DiscordRpcStatus::InvalidClientId(msg));
                }
                ConnectResult::NotRunning => {
                    set_status(&status, DiscordRpcStatus::WaitingForDiscord);
                }
            }
        }

        if dirty {
            if let Some((ref mut p, ref user)) = pipe {
                if current.enabled {
                    let payload = build_set_activity_payload(
                        pid,
                        start_epoch,
                        &current.details,
                        &current.state,
                        nonce,
                    );
                    nonce = nonce.wrapping_add(1);
                    let frame = encode_ipc_frame(1, &payload);
                    if p.write_all(&frame).is_ok() {
                        if let Ok((op, body)) = read_ipc_frame_timeout(p, Duration::from_millis(1200)) {
                            if let Err(err) = parse_ipc_handshake_reply(op, &body) {
                                set_status(&status, DiscordRpcStatus::InvalidClientId(err));
                                pipe = None;
                            } else {
                                dirty = false;
                                was_publishing_activity = true;
                                set_status(&status, DiscordRpcStatus::Connected(user.clone()));
                            }
                        } else {
                            pipe = None;
                            set_status(&status, DiscordRpcStatus::WaitingForDiscord);
                        }
                    } else {
                        pipe = None;
                        set_status(&status, DiscordRpcStatus::WaitingForDiscord);
                    }
                } else {
                    // Passive mode: Discord Rich Presence is off, clear activity if previously published,
                    // while keeping only the consented Discord display username cached for live activity.
                    if was_publishing_activity {
                        let clear = json!({
                            "cmd": "SET_ACTIVITY",
                            "args": { "pid": pid },
                            "nonce": format!("tsedit-clear-{nonce}"),
                        });
                        nonce = nonce.wrapping_add(1);
                        let _ = p.write_all(&encode_ipc_frame(1, &clear));
                        let _ = read_ipc_frame_timeout(p, Duration::from_millis(600));
                        was_publishing_activity = false;
                    }
                    dirty = false;
                    set_status(&status, DiscordRpcStatus::Connected(user.clone()));
                }
            }
        }

        let wait = if pipe.is_none() {
            Duration::from_secs(3)
        } else {
            Duration::from_millis(250)
        };
        match rx.recv_timeout(wait) {
            Ok(next) => {
                if next != current {
                    current = next;
                    dirty = true;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(windows)]
fn detect_system_discord_locale(fallback: crate::options::AppLanguage) -> crate::options::DiscordLocale {
    use crate::options::{AppLanguage, DiscordLocale};
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    let lang_id = unsafe { GetUserDefaultUILanguage() } & 0x03FF;
    match lang_id {
        0x0A => DiscordLocale::Spanish,
        0x09 => DiscordLocale::English,
        0x07 => DiscordLocale::German,
        0x0C => DiscordLocale::French,
        0x16 => DiscordLocale::Portuguese,
        0x10 => DiscordLocale::Italian,
        0x19 => DiscordLocale::Russian,
        0x04 => DiscordLocale::Chinese,
        0x11 => DiscordLocale::Japanese,
        0x12 => DiscordLocale::Korean,
        0x15 => DiscordLocale::Polish,
        0x1F => DiscordLocale::Turkish,
        _ => match fallback.resolve() {
            AppLanguage::Spanish => DiscordLocale::Spanish,
            AppLanguage::Chinese => DiscordLocale::Chinese,
            AppLanguage::French => DiscordLocale::French,
            AppLanguage::Portuguese => DiscordLocale::Portuguese,
            AppLanguage::Russian => DiscordLocale::Russian,
            AppLanguage::German => DiscordLocale::German,
            AppLanguage::Japanese => DiscordLocale::Japanese,
            AppLanguage::Korean => DiscordLocale::Korean,
            AppLanguage::Turkish => DiscordLocale::Turkish,
            _ => DiscordLocale::English,
        },
    }
}

#[cfg(not(windows))]
fn detect_system_discord_locale(fallback: crate::options::AppLanguage) -> crate::options::DiscordLocale {
    use crate::options::{AppLanguage, DiscordLocale};
    match fallback.resolve() {
        AppLanguage::Spanish => DiscordLocale::Spanish,
        AppLanguage::Chinese => DiscordLocale::Chinese,
        AppLanguage::French => DiscordLocale::French,
        AppLanguage::Portuguese => DiscordLocale::Portuguese,
        AppLanguage::Russian => DiscordLocale::Russian,
        AppLanguage::German => DiscordLocale::German,
        AppLanguage::Japanese => DiscordLocale::Japanese,
        AppLanguage::Korean => DiscordLocale::Korean,
        AppLanguage::Turkish => DiscordLocale::Turkish,
        _ => DiscordLocale::English,
    }
}

/// Returns the localized Discord Rich Presence details line without any `TSedit · ` prefix.
pub fn format_discord_details(
    locale: crate::options::DiscordLocale,
    app_lang: crate::options::AppLanguage,
) -> &'static str {
    use crate::options::DiscordLocale;
    let resolved = if locale == DiscordLocale::Auto {
        detect_system_discord_locale(app_lang)
    } else {
        locale
    };
    match resolved {
        DiscordLocale::Auto | DiscordLocale::Spanish => "Analizando o editando el archivo:",
        DiscordLocale::English => "Analyzing or editing file:",
        DiscordLocale::German => "Analysiere oder bearbeite Datei:",
        DiscordLocale::French => "Analyse ou édition du fichier :",
        DiscordLocale::Portuguese => "Analisando ou editando o arquivo:",
        DiscordLocale::Italian => "Analisi o modifica del file:",
        DiscordLocale::Russian => "Анализ или редактирование файла:",
        DiscordLocale::Chinese => "正在分析或编辑文件：",
        DiscordLocale::Japanese => "ファイルを解析・編集中:",
        DiscordLocale::Korean => "파일 분석 또는 편집 중:",
        DiscordLocale::Polish => "Analizowanie lub edytowanie pliku:",
        DiscordLocale::Turkish => "Dosya inceleniyor veya düzenleniyor:",
    }
}

pub fn format_discord_idle_state(
    locale: crate::options::DiscordLocale,
    app_lang: crate::options::AppLanguage,
) -> &'static str {
    use crate::options::DiscordLocale;
    let resolved = if locale == DiscordLocale::Auto {
        detect_system_discord_locale(app_lang)
    } else {
        locale
    };
    match resolved {
        DiscordLocale::Auto | DiscordLocale::Spanish => "En el menú de inicio",
        DiscordLocale::English => "Home Menu",
        DiscordLocale::German => "Startmenü",
        DiscordLocale::French => "Menu principal",
        DiscordLocale::Portuguese => "Menu inicial",
        DiscordLocale::Italian => "Menu principale",
        DiscordLocale::Russian => "Главное меню",
        DiscordLocale::Chinese => "主菜单",
        DiscordLocale::Japanese => "ホームメニュー",
        DiscordLocale::Korean => "홈 메뉴",
        DiscordLocale::Polish => "Menu główne",
        DiscordLocale::Turkish => "Ana menü",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_discord_ipc_set_activity_frame_cleanly() {
        let payload = build_set_activity_payload(
            4242,
            1_700_000_000,
            "Analizando o editando el archivo:",
            "Hololive Shirakami Fubuki as",
            7,
        );
        let frame = encode_ipc_frame(1, &payload);
        let op = u32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]);
        let len = u32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]) as usize;
        assert_eq!(op, 1);
        assert_eq!(len + 8, frame.len());
        let parsed: Value = serde_json::from_slice(&frame[8..]).expect("valid discord json");
        assert_eq!(parsed["cmd"], "SET_ACTIVITY");
        assert_eq!(
            parsed["args"]["activity"]["details"],
            "Analizando o editando el archivo:"
        );
        assert_eq!(
            parsed["args"]["activity"]["state"],
            "Hololive Shirakami Fubuki as"
        );
        assert_eq!(
            format_discord_details(crate::options::DiscordLocale::German, crate::options::AppLanguage::Spanish),
            "Analysiere oder bearbeite Datei:"
        );
        assert_eq!(
            format_discord_details(crate::options::DiscordLocale::Japanese, crate::options::AppLanguage::Spanish),
            "ファイルを解析・編集中:"
        );
    }

    #[test]
    fn detects_invalid_client_id_handshake_close_frame() {
        let err_json = br#"{"code":4000,"message":"Invalid Client ID"}"#;
        let err = parse_ipc_handshake_reply(2, err_json).expect_err("op 2 must fail");
        assert!(err.contains("4000") && err.contains("Invalid Client ID"));

        let ok_json = br#"{"cmd":"DISPATCH","evt":"READY","data":{"user":{"username":"teqiang_test"}}}"#;
        let user = parse_ipc_handshake_reply(1, ok_json).expect("READY must pass");
        assert_eq!(user, "teqiang_test");
        assert_eq!(normalize_client_id(""), "1586968710504255623");
        assert_eq!(normalize_client_id("1324501928374650912"), "1586968710504255623");
    }
}
