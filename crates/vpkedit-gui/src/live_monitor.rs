use serde::{Deserialize, Serialize};
use std::net::UdpSocket;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const MONITOR_UDP_PORT: u16 = 47820;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorHeartbeat {
    pub id: String,
    pub user: String,
    pub has_discord: bool,
    pub file: String,
    pub vpk: String,
    pub arch: String,
    pub ver: String,
    pub ts: u64,
    #[serde(default)]
    pub offline: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MonitorReportCmd {
    allowed: bool,
    relay_url: String,
    user: String,
    has_discord: bool,
    file: String,
    vpk: String,
}

pub struct LiveMonitorReporter {
    tx: Sender<MonitorReportCmd>,
}

impl LiveMonitorReporter {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel::<MonitorReportCmd>();
        std::thread::spawn(move || reporter_loop(rx));
        Self { tx }
    }

    pub fn update(
        &self,
        allowed: bool,
        relay_url: &str,
        user: &str,
        has_discord: bool,
        file: &str,
        vpk: &str,
    ) {
        let _ = self.tx.send(MonitorReportCmd {
            allowed,
            relay_url: relay_url.trim().trim_end_matches('/').to_string(),
            user: user.trim().to_string(),
            has_discord,
            file: file.trim().to_string(),
            vpk: vpk.trim().to_string(),
        });
    }
}

fn current_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn build_session_id() -> String {
    let pid = std::process::id();
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("ts-{pid:x}-{t:x}")
}

fn current_arch_label() -> &'static str {
    if cfg!(windows) {
        if cfg!(target_pointer_width = "32") {
            "Win x32"
        } else {
            "Win x64"
        }
    } else if cfg!(target_os = "linux") {
        if cfg!(target_pointer_width = "32") {
            "Linux x32"
        } else {
            "Linux x64"
        }
    } else {
        "Desktop"
    }
}

fn reporter_loop(rx: Receiver<MonitorReportCmd>) {
    let session_id = build_session_id();
    let udp = UdpSocket::bind("0.0.0.0:0").ok();
    if let Some(ref sock) = udp {
        let _ = sock.set_broadcast(true);
    }

    let mut current = MonitorReportCmd {
        allowed: false,
        relay_url: String::new(),
        user: String::new(),
        has_discord: false,
        file: String::new(),
        vpk: String::new(),
    };
    let mut was_online = false;
    let mut last_sent = Instant::now() - Duration::from_secs(30);
    let mut dirty = false;

    loop {
        while let Ok(next) = rx.try_recv() {
            if next != current {
                current = next;
                dirty = true;
            }
        }

        if !current.allowed {
            if was_online {
                let offline_pkt = MonitorHeartbeat {
                    id: session_id.clone(),
                    user: current.user.clone(),
                    has_discord: current.has_discord,
                    file: String::new(),
                    vpk: String::new(),
                    arch: current_arch_label().to_string(),
                    ver: "0.6-BETA".to_string(),
                    ts: current_epoch_secs(),
                    offline: true,
                };
                send_heartbeat(udp.as_ref(), &current.relay_url, &offline_pkt);
                was_online = false;
            }
            match rx.recv() {
                Ok(next) => {
                    current = next;
                    dirty = true;
                    continue;
                }
                Err(_) => return,
            }
        }

        if dirty || last_sent.elapsed() >= Duration::from_secs(6) {
            let pkt = MonitorHeartbeat {
                id: session_id.clone(),
                user: if current.user.is_empty() {
                    "Usuario TSedit".to_string()
                } else {
                    current.user.clone()
                },
                has_discord: current.has_discord,
                file: current.file.clone(),
                vpk: current.vpk.clone(),
                arch: current_arch_label().to_string(),
                ver: "0.6-BETA".to_string(),
                ts: current_epoch_secs(),
                offline: false,
            };
            send_heartbeat(udp.as_ref(), &current.relay_url, &pkt);
            was_online = true;
            dirty = false;
            last_sent = Instant::now();
        }

        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(next) => {
                if next != current {
                    current = next;
                    dirty = true;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                if was_online {
                    let offline_pkt = MonitorHeartbeat {
                        id: session_id,
                        user: current.user,
                        has_discord: current.has_discord,
                        file: String::new(),
                        vpk: String::new(),
                        arch: current_arch_label().to_string(),
                        ver: "0.6-BETA".to_string(),
                        ts: current_epoch_secs(),
                        offline: true,
                    };
                    send_heartbeat(udp.as_ref(), &current.relay_url, &offline_pkt);
                }
                return;
            }
        }
    }
}

fn send_heartbeat(udp: Option<&UdpSocket>, relay_url: &str, pkt: &MonitorHeartbeat) {
    let Ok(json_bytes) = serde_json::to_vec(pkt) else {
        return;
    };
    if let Some(sock) = udp {
        let _ = sock.send_to(&json_bytes, ("127.0.0.1", MONITOR_UDP_PORT));
        let _ = sock.send_to(&json_bytes, ("255.255.255.255", MONITOR_UDP_PORT));
    }
    if !relay_url.is_empty() {
        let target = format!("{}/heartbeat", relay_url.trim_end_matches('/'));
        let _ = post_json_http(&target, &json_bytes);
    }
}

#[cfg(windows)]
fn post_json_http(url: &str, body: &[u8]) -> Result<(), String> {
    use std::ffi::c_void;
    use std::ptr;

    let (is_https, rest) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else {
        return Err("Unsupported URL scheme".into());
    };
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().unwrap_or(if is_https { 443 } else { 80 })),
        None => (host_port, if is_https { 443 } else { 80 }),
    };

    type Hinternet = *mut c_void;
    const INTERNET_OPEN_TYPE_PRECONFIG: u32 = 0;
    const INTERNET_SERVICE_HTTP: u32 = 3;
    const INTERNET_FLAG_NO_CACHE_WRITE: u32 = 0x0400_0000;
    const INTERNET_FLAG_RELOAD: u32 = 0x8000_0000;
    const INTERNET_FLAG_SECURE: u32 = 0x0080_0000;

    #[link(name = "wininet")]
    extern "system" {
        fn InternetOpenW(
            agent: *const u16,
            access_type: u32,
            proxy: *const u16,
            bypass: *const u16,
            flags: u32,
        ) -> Hinternet;
        fn InternetConnectW(
            internet: Hinternet,
            server: *const u16,
            port: u16,
            user: *const u16,
            pass: *const u16,
            service: u32,
            flags: u32,
            context: usize,
        ) -> Hinternet;
        fn HttpOpenRequestW(
            connect: Hinternet,
            verb: *const u16,
            object: *const u16,
            version: *const u16,
            referer: *const u16,
            accept_types: *const *const u16,
            flags: u32,
            context: usize,
        ) -> Hinternet;
        fn HttpSendRequestW(
            request: Hinternet,
            headers: *const u16,
            headers_len: u32,
            optional: *const c_void,
            optional_len: u32,
        ) -> i32;
        fn InternetCloseHandle(handle: Hinternet) -> i32;
    }

    let to_wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let agent = to_wide("TSedit-LiveClient/0.6");
    let w_host = to_wide(host);
    let w_verb = to_wide("POST");
    let w_path = to_wide(path);
    let w_hdr = to_wide("Content-Type: application/json\r\n");
    let mut flags = INTERNET_FLAG_RELOAD | INTERNET_FLAG_NO_CACHE_WRITE;
    if is_https {
        flags |= INTERNET_FLAG_SECURE;
    }

    unsafe {
        let h_net = InternetOpenW(agent.as_ptr(), INTERNET_OPEN_TYPE_PRECONFIG, ptr::null(), ptr::null(), 0);
        if h_net.is_null() {
            return Err("InternetOpenW failed".into());
        }
        let h_conn = InternetConnectW(
            h_net,
            w_host.as_ptr(),
            port,
            ptr::null(),
            ptr::null(),
            INTERNET_SERVICE_HTTP,
            0,
            0,
        );
        if h_conn.is_null() {
            InternetCloseHandle(h_net);
            return Err("InternetConnectW failed".into());
        }
        let h_req = HttpOpenRequestW(
            h_conn,
            w_verb.as_ptr(),
            w_path.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            flags,
            0,
        );
        let ok = if h_req.is_null() {
            false
        } else {
            let res = HttpSendRequestW(
                h_req,
                w_hdr.as_ptr(),
                (w_hdr.len().saturating_sub(1)) as u32,
                body.as_ptr() as *const c_void,
                body.len() as u32,
            );
            InternetCloseHandle(h_req);
            res != 0
        };
        InternetCloseHandle(h_conn);
        InternetCloseHandle(h_net);
        if ok {
            Ok(())
        } else {
            Err("HttpSendRequestW failed".into())
        }
    }
}

#[cfg(not(windows))]
fn post_json_http(url: &str, body: &[u8]) -> Result<(), String> {
    let body_str = std::str::from_utf8(body).unwrap_or("{}");
    let st = std::process::Command::new("curl")
        .args([
            "-fsS",
            "--max-time",
            "4",
            "-X",
            "POST",
            "-H",
            "Content-Type: application/json",
            "-d",
            body_str,
            url,
        ])
        .status()
        .map_err(|e| e.to_string())?;
    if st.success() {
        Ok(())
    } else {
        Err("curl post failed".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heartbeat_json_contains_only_consent_safe_fields() {
        let pkt = MonitorHeartbeat {
            id: "ts-test-1".into(),
            user: "teqiang_test".into(),
            has_discord: true,
            file: "hunter.mdl".into(),
            vpk: "Hunter Remastered".into(),
            arch: "Win x64".into(),
            ver: "0.6-BETA".into(),
            ts: 1_700_000_000,
            offline: false,
        };
        let raw = serde_json::to_string(&pkt).unwrap();
        let parsed: MonitorHeartbeat = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed.user, "teqiang_test");
        assert_eq!(parsed.file, "hunter.mdl");
        assert!(!parsed.offline);
    }
}
