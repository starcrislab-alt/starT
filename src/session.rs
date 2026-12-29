use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Protocol {
    Ssh,
    Telnet,
}

impl Default for Protocol {
    fn default() -> Self {
        Protocol::Ssh
    }
}

impl Protocol {
    pub fn default_port(self) -> u16 {
        match self {
            Protocol::Ssh => 22,
            Protocol::Telnet => 23,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Protocol::Ssh => "SSH",
            Protocol::Telnet => "Telnet",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthMethod {
    Password,
    PrivateKey,
}

impl Default for AuthMethod {
    fn default() -> Self {
        AuthMethod::Password
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionProfile {
    pub id: String,
    pub name: String,
    pub protocol: Protocol,
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub auth_method: AuthMethod,
    #[serde(default)]
    pub encrypted_password: String,
    #[serde(default)]
    pub private_key_path: String,
    #[serde(default)]
    pub save_password: bool,
    #[serde(default)]
    pub auto_log: bool,
    #[serde(default)]
    pub log_dir: String,
    #[serde(default = "default_term_type")]
    pub term_type: String,
    #[serde(default = "default_true")]
    pub keepalive_enabled: bool,
    #[serde(default = "default_keepalive_secs")]
    pub keepalive_interval_secs: u32,
}

fn default_term_type() -> String {
    "xterm-256color".to_string()
}

fn default_keepalive_secs() -> u32 {
    30
}

impl Default for SessionProfile {
    fn default() -> Self {
        Self {
            id: generate_id(),
            name: String::new(),
            protocol: Protocol::Ssh,
            host: String::new(),
            port: 22,
            username: "root".to_string(),
            auth_method: AuthMethod::Password,
            encrypted_password: String::new(),
            private_key_path: String::new(),
            save_password: false,
            auto_log: false,
            log_dir: default_log_dir().to_string_lossy().to_string(),
            term_type: default_term_type(),
            keepalive_enabled: true,
            keepalive_interval_secs: default_keepalive_secs(),
        }
    }
}

impl SessionProfile {
    pub fn effective_keepalive_secs(&self) -> Option<u32> {
        if self.keepalive_enabled && self.keepalive_interval_secs > 0 {
            Some(self.keepalive_interval_secs.clamp(5, 3600))
        } else {
            None
        }
    }
    pub fn display_title(&self) -> String {
        if !self.name.trim().is_empty() {
            self.name.trim().to_string()
        } else if !self.username.trim().is_empty() && self.protocol == Protocol::Ssh {
            format!("{}@{}", self.username.trim(), self.host.trim())
        } else {
            format!("{}:{}", self.host.trim(), self.port)
        }
    }

    pub fn set_password_plain(&mut self, plain: &str) {
        if self.save_password && !plain.is_empty() {
            self.encrypted_password = dpapi_encrypt(plain.as_bytes()).unwrap_or_default();
        } else {
            self.encrypted_password.clear();
        }
    }

    pub fn get_password_plain(&self) -> String {
        if self.encrypted_password.is_empty() {
            return String::new();
        }
        dpapi_decrypt(&self.encrypted_password)
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_font_name")]
    pub font_name: String,
    #[serde(default = "default_font_size")]
    pub font_size: i32,
    #[serde(default = "default_scrollback")]
    pub scrollback_lines: usize,
    #[serde(default = "default_true")]
    pub right_click_paste: bool,
    #[serde(default)]
    pub copy_on_select: bool,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub sessions: Vec<SessionProfile>,
}

fn default_language() -> String {
    "auto".to_string()
}

fn default_font_name() -> String {
    "Cascadia Mono".to_string()
}

fn default_font_size() -> i32 {
    11
}

fn default_scrollback() -> usize {
    5000
}

fn default_true() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            font_name: default_font_name(),
            font_size: default_font_size(),
            scrollback_lines: default_scrollback(),
            right_click_paste: true,
            copy_on_select: false,
            language: default_language(),
            sessions: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        // Portable mode: if sessions.json exists next to the executable, use it.
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let portable = dir.join("sessions.json");
                if portable.exists() {
                    return portable;
                }
            }
        }
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("starT").join("sessions.json");
        }
        PathBuf::from("sessions.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        Self::load_from(&path)
    }

    pub fn load_from(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::config_path();
        self.save_to(&path)
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        fs::write(path, json)
    }

    pub fn upsert_session(&mut self, profile: SessionProfile) {
        if let Some(existing) = self.sessions.iter_mut().find(|s| s.id == profile.id) {
            *existing = profile;
        } else {
            self.sessions.push(profile);
        }
    }

    pub fn delete_session(&mut self, id: &str) {
        self.sessions.retain(|s| s.id != id);
    }
}

pub fn default_log_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("starT").join("logs")
    } else {
        PathBuf::from("logs")
    }
}

pub fn generate_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("s_{:x}", nanos)
}

/// Encrypt bytes with Windows DPAPI (per-user encryption, zero external deps).
pub fn dpapi_encrypt(plain: &[u8]) -> Option<String> {
    if plain.is_empty() {
        return Some(String::new());
    }
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: plain.len() as u32,
        pbData: plain.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        return None;
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let encoded = b64_encode(slice);
    unsafe {
        LocalFree(out_blob.pbData as _);
    }
    Some(encoded)
}

/// Decrypt DPAPI-protected base64 string.
pub fn dpapi_decrypt(encoded: &str) -> Option<Vec<u8>> {
    let raw = b64_decode(encoded)?;
    if raw.is_empty() {
        return Some(Vec::new());
    }
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: raw.len() as u32,
        pbData: raw.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        return None;
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let plain = slice.to_vec();
    unsafe {
        LocalFree(out_blob.pbData as _);
    }
    Some(plain)
}

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_TABLE[((n >> 18) & 63) as usize] as char);
        out.push(B64_TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn b64_val(c: u8) -> Option<u32> {
    match c {
        b'A'..=b'Z' => Some((c - b'A') as u32),
        b'a'..=b'z' => Some((c - b'a' + 26) as u32),
        b'0'..=b'9' => Some((c - b'0' + 52) as u32),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn b64_decode(input: &str) -> Option<Vec<u8>> {
    let bytes: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if bytes.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks_exact(4) {
        let v0 = b64_val(chunk[0])?;
        let v1 = b64_val(chunk[1])?;
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';
        let v2 = if pad2 { 0 } else { b64_val(chunk[2])? };
        let v3 = if pad3 { 0 } else { b64_val(chunk[3])? };
        let n = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
        out.push(((n >> 16) & 0xFF) as u8);
        if !pad2 {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if !pad3 {
            out.push((n & 0xFF) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_roundtrip() {
        let secret = "s3cr3t-P@ssw0rd!한글";
        let enc = dpapi_encrypt(secret.as_bytes()).expect("dpapi encrypt");
        let dec = dpapi_decrypt(&enc).expect("dpapi decrypt");
        assert_eq!(String::from_utf8(dec).unwrap(), secret);
    }

    #[test]
    fn config_save_and_load() {
        let path = std::env::temp_dir().join("start_config_test.json");
        let mut cfg = AppConfig::default();
        let mut p = SessionProfile::default();
        p.name = "Prod Linux".to_string();
        p.host = "192.168.1.10".to_string();
        p.save_password = true;
        p.set_password_plain("my_pass");
        cfg.upsert_session(p.clone());
        cfg.save_to(&path).unwrap();

        let loaded = AppConfig::load_from(&path);
        assert_eq!(loaded.sessions.len(), 1);
        assert_eq!(loaded.sessions[0].name, "Prod Linux");
        assert_eq!(loaded.sessions[0].get_password_plain(), "my_pass");
        assert_eq!(loaded.sessions[0].effective_keepalive_secs(), Some(30));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn keepalive_options_and_defaults() {
        let mut p = SessionProfile::default();
        assert_eq!(p.effective_keepalive_secs(), Some(30));
        p.keepalive_interval_secs = 2; // clamped to minimum 5s
        assert_eq!(p.effective_keepalive_secs(), Some(5));
        p.keepalive_enabled = false;
        assert_eq!(p.effective_keepalive_secs(), None);
        p.keepalive_enabled = true;
        p.keepalive_interval_secs = 0;
        assert_eq!(p.effective_keepalive_secs(), None);
    }
}
