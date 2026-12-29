#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod i18n;
mod logger;
mod protocol;
mod session;
mod terminal;
mod ui;

use crate::session::{AuthMethod, Protocol, SessionProfile};

fn main() {
    let initial = parse_cli_args();
    ui::run_app(initial);
}

/// Optional quick-connect CLI arguments:
///   starT.exe ssh://root@host:22 -i C:\keys\id_ed25519 -k 30
///   starT.exe -i C:\keys\id_ed25519 user@host
///   starT.exe telnet://host:23 -k 60
fn parse_cli_args() -> Option<SessionProfile> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return None;
    }

    let mut target: Option<String> = None;
    let mut key_path: Option<String> = None;
    let mut keepalive_secs: Option<u32> = None;
    let mut port_override: Option<u16> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-i" | "--key" | "--identity" if i + 1 < args.len() => {
                key_path = Some(args[i + 1].trim_matches('"').to_string());
                i += 2;
            }
            "-k" | "--keepalive" if i + 1 < args.len() => {
                if let Ok(sec) = args[i + 1].parse::<u32>() {
                    keepalive_secs = Some(sec);
                }
                i += 2;
            }
            "-p" | "--port" if i + 1 < args.len() => {
                if let Ok(p) = args[i + 1].parse::<u16>() {
                    port_override = Some(p);
                }
                i += 2;
            }
            other if !other.starts_with('-') => {
                target = Some(other.to_string());
                i += 1;
            }
            _ => {
                i += 1;
            }
        }
    }

    let arg = target?;
    let (protocol, rest) = if let Some(r) = arg.strip_prefix("ssh://") {
        (Protocol::Ssh, r)
    } else if let Some(r) = arg.strip_prefix("telnet://") {
        (Protocol::Telnet, r)
    } else {
        (Protocol::Ssh, arg.as_str())
    };

    let (username, hostport) = match rest.split_once('@') {
        Some((u, hp)) => (u.to_string(), hp),
        None => (String::new(), rest),
    };
    let hostport = hostport.trim_end_matches('/');
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) => (
            h.to_string(),
            p.parse::<u16>().unwrap_or_else(|_| protocol.default_port()),
        ),
        None => (hostport.to_string(), protocol.default_port()),
    };

    if host.is_empty() {
        return None;
    }

    let mut profile = SessionProfile::default();
    profile.protocol = protocol;
    profile.host = host;
    profile.port = port_override.unwrap_or(port);
    if !username.is_empty() {
        profile.username = username;
    }
    if let Some(kp) = key_path {
        profile.auth_method = AuthMethod::PrivateKey;
        profile.private_key_path = kp;
    }
    if let Some(ka) = keepalive_secs {
        profile.keepalive_enabled = ka > 0;
        profile.keepalive_interval_secs = ka;
    }
    Some(profile)
}
