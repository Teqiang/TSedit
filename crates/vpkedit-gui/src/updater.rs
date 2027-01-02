//! Lightweight Windows-native asynchronous update checker for TSedit via GitHub Releases.

use std::sync::mpsc::{self, Receiver};

pub const CURRENT_VERSION_STR: &str = "0.7.0";
pub const GITHUB_RELEASES_API: &str = "https://api.github.com/repos/Teqiang/TSedit/releases/latest";
pub const GITHUB_RELEASES_PAGE: &str = "https://github.com/Teqiang/TSedit/releases";

#[derive(Debug, Clone)]
pub enum UpdateCheckState {
    Idle,
    Checking,
    UpToDate {
        current: String,
        latest_tag: String,
    },
    UpdateAvailable {
        latest_tag: String,
        html_url: String,
        notes: String,
    },
    Error(String),
}

pub struct UpdateChecker {
    pub show_dialog: bool,
    pub state: UpdateCheckState,
    rx: Option<Receiver<UpdateCheckState>>,
}

impl UpdateChecker {
    pub fn new() -> Self {
        Self {
            show_dialog: false,
            state: UpdateCheckState::Idle,
            rx: None,
        }
    }

    pub fn start_check(&mut self, ctx: &eframe::egui::Context) {
        self.show_dialog = true;
        self.state = UpdateCheckState::Checking;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let egui_ctx = ctx.clone();

        std::thread::spawn(move || {
            let result = check_github_latest();
            let _ = tx.send(result);
            egui_ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        if let Some(ref rx) = self.rx {
            if let Ok(next) = rx.try_recv() {
                self.state = next;
                self.rx = None;
            }
        }
    }
}

pub fn parse_semver_tuple(raw: &str) -> (u32, u32, u32) {
    let clean = raw
        .trim()
        .trim_start_matches(|c: char| !c.is_ascii_digit());
    let main_part = clean.split('-').next().unwrap_or(clean);
    let mut nums = main_part.split('.').map(|p| {
        p.chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u32>()
            .unwrap_or(0)
    });
    (
        nums.next().unwrap_or(0),
        nums.next().unwrap_or(0),
        nums.next().unwrap_or(0),
    )
}

pub fn is_newer_version(current: &str, remote: &str) -> bool {
    let c = parse_semver_tuple(current);
    let r = parse_semver_tuple(remote);
    if r != c {
        return r > c;
    }
    // Same numeric triple (e.g. 0.5.0 vs 0.5.0 stable release vs local 0.5.0-beta)
    current.contains("beta") && !remote.to_ascii_lowercase().contains("beta")
}

fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let idx = json.find(&needle)?;
    let rest = &json[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after_colon = rest[colon + 1..].trim_start();
    if !after_colon.starts_with('"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = after_colon[1..].chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => {}
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => break,
            },
            other => out.push(other),
        }
    }
    None
}

pub fn evaluate_release_json(json: &str) -> UpdateCheckState {
    if let Some(tag) = extract_json_string(json, "tag_name") {
        let url = extract_json_string(json, "html_url")
            .unwrap_or_else(|| GITHUB_RELEASES_PAGE.to_string());
        let body = extract_json_string(json, "body").unwrap_or_default();
        if is_newer_version(CURRENT_VERSION_STR, &tag) {
            UpdateCheckState::UpdateAvailable {
                latest_tag: tag,
                html_url: url,
                notes: body,
            }
        } else {
            UpdateCheckState::UpToDate {
                current: format!("v{CURRENT_VERSION_STR}"),
                latest_tag: tag,
            }
        }
    } else if let Some(msg) = extract_json_string(json, "message") {
        UpdateCheckState::Error(msg)
    } else {
        UpdateCheckState::Error("Invalid response from release server.".into())
    }
}

#[cfg(windows)]
fn check_github_latest() -> UpdateCheckState {
    match fetch_https_wininet(GITHUB_RELEASES_API) {
        Ok(body) => evaluate_release_json(&body),
        Err(err) => UpdateCheckState::Error(err),
    }
}

#[cfg(target_os = "linux")]
fn check_github_latest() -> UpdateCheckState {
    let curl = std::process::Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "8",
            "-H",
            "Accept: application/vnd.github+json",
            "-A",
            "TSedit-Updater/0.7",
            GITHUB_RELEASES_API,
        ])
        .output();
    if let Ok(out) = curl {
        if out.status.success() {
            return evaluate_release_json(&String::from_utf8_lossy(&out.stdout));
        }
    }
    let wget = std::process::Command::new("wget")
        .args([
            "-qO-",
            "-T",
            "8",
            "--header=Accept: application/vnd.github+json",
            "--user-agent=TSedit-Updater/0.7",
            GITHUB_RELEASES_API,
        ])
        .output();
    if let Ok(out) = wget {
        if out.status.success() {
            return evaluate_release_json(&String::from_utf8_lossy(&out.stdout));
        }
    }
    UpdateCheckState::Error("Could not reach GitHub API (install curl or wget).".into())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn check_github_latest() -> UpdateCheckState {
    UpdateCheckState::Error("Unsupported OS".into())
}

#[cfg(windows)]
fn fetch_https_wininet(url: &str) -> Result<String, String> {
    use std::ffi::c_void;
    use std::ptr;

    type Hinternet = *mut c_void;
    const INTERNET_OPEN_TYPE_PRECONFIG: u32 = 0;
    const INTERNET_FLAG_RELOAD: u32 = 0x8000_0000;
    const INTERNET_FLAG_NO_CACHE_WRITE: u32 = 0x0400_0000;
    const INTERNET_FLAG_SECURE: u32 = 0x0080_0000;

    #[link(name = "wininet")]
    extern "system" {
        fn InternetOpenW(
            lpsz_agent: *const u16,
            dw_access_type: u32,
            lpsz_proxy: *const u16,
            lpsz_proxy_bypass: *const u16,
            dw_flags: u32,
        ) -> Hinternet;
        fn InternetOpenUrlW(
            h_internet: Hinternet,
            lpsz_url: *const u16,
            lpsz_headers: *const u16,
            dw_headers_length: u32,
            dw_flags: u32,
            dw_context: usize,
        ) -> Hinternet;
        fn InternetReadFile(
            h_file: Hinternet,
            lp_buffer: *mut u8,
            dw_number_of_bytes_to_read: u32,
            lpdw_number_of_bytes_read: *mut u32,
        ) -> i32;
        fn InternetCloseHandle(h_internet: Hinternet) -> i32;
    }

    let to_wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let agent = to_wide("TSedit-Updater/0.7");
    let target = to_wide(url);
    let headers = to_wide("Accept: application/vnd.github+json\r\n");

    unsafe {
        let h_net = InternetOpenW(
            agent.as_ptr(),
            INTERNET_OPEN_TYPE_PRECONFIG,
            ptr::null(),
            ptr::null(),
            0,
        );
        if h_net.is_null() {
            return Err("Could not initialize Windows network session.".into());
        }

        let flags = INTERNET_FLAG_RELOAD | INTERNET_FLAG_NO_CACHE_WRITE | INTERNET_FLAG_SECURE;
        let h_url = InternetOpenUrlW(
            h_net,
            target.as_ptr(),
            headers.as_ptr(),
            (headers.len().saturating_sub(1)) as u32,
            flags,
            0,
        );
        if h_url.is_null() {
            InternetCloseHandle(h_net);
            return Err("Could not reach update server (offline or release repository not published yet).".into());
        }

        let mut raw = Vec::with_capacity(4096);
        let mut buf = [0u8; 4096];
        let mut bytes_read = 0u32;
        while raw.len() < 512 * 1024 {
            let ok = InternetReadFile(h_url, buf.as_mut_ptr(), buf.len() as u32, &mut bytes_read);
            if ok == 0 || bytes_read == 0 {
                break;
            }
            raw.extend_from_slice(&buf[..bytes_read as usize]);
        }

        InternetCloseHandle(h_url);
        InternetCloseHandle(h_net);

        String::from_utf8(raw).map_err(|_| "Invalid UTF-8 payload from release server.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_and_github_json_parse_work() {
        assert!(is_newer_version("0.7.0", "v0.8.0"));
        assert!(is_newer_version("0.6.0-beta", "v0.7.0"));
        assert!(is_newer_version("0.6.0-beta", "v0.6.0"));
        assert!(!is_newer_version("0.7.0", "v0.7.0"));
        assert!(!is_newer_version("0.6.0-beta", "v0.5.0"));

        let sample = r#"{
          "tag_name": "v0.8.0",
          "html_url": "https://github.com/Teqiang/TSedit/releases/tag/v0.8.0",
          "body": "Mejoras en VTF y 3D"
        }"#;
        match evaluate_release_json(sample) {
            UpdateCheckState::UpdateAvailable { latest_tag, html_url, notes } => {
                assert_eq!(latest_tag, "v0.8.0");
                assert!(html_url.ends_with("v0.8.0"));
                assert!(notes.contains("VTF"));
            }
            other => panic!("expected UpdateAvailable, got {other:?}"),
        }
    }
}
