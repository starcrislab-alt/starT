use crate::protocol::{ConnCmd, ConnEvent, ConnectRequest, EventSink};
use crate::session::AuthMethod;
use russh::client::{self, KeyboardInteractiveAuthResponse};
use russh::keys::{decode_secret_key, load_secret_key, HashAlg, PrivateKey, PrivateKeyWithHashAlg};
use russh::{ChannelMsg, Disconnect};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

struct SshClientHandler {
    tab_id: u64,
    sink: EventSink,
}

impl client::Handler for SshClientHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        _server_public_key: &russh::keys::PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        Ok(true)
    }

    async fn auth_banner(
        &mut self,
        banner: &str,
        _session: &mut client::Session,
    ) -> Result<(), Self::Error> {
        if !banner.is_empty() {
            let formatted = banner.replace('\n', "\r\n");
            self.sink
                .emit(self.tab_id, ConnEvent::Data(formatted.into_bytes()));
        }
        Ok(())
    }
}

/// Loads an SSH private key (PEM RSA/Ed25519, OpenSSH, PKCS#8, ECDSA, PuTTY .ppk).
/// Strips accidental surrounding quotes and handles UTF-8 BOM / CRLF cleanly.
pub fn load_private_key_file(raw_path: &str, passphrase: Option<&str>) -> Result<PrivateKey, String> {
    let trimmed = raw_path.trim().trim_matches('"');
    if trimmed.is_empty() {
        return Err("SSH 개인키 파일 경로가 비어 있습니다.".to_string());
    }
    let path = Path::new(trimmed);
    if !path.exists() {
        return Err(format!("SSH 개인키 파일을 찾을 수 없습니다: {}", trimmed));
    }

    match load_secret_key(path, passphrase) {
        Ok(key) => Ok(key),
        Err(first_err) => {
            // Fallback: strip UTF-8 BOM or normalize CRLF -> LF for Windows-edited .pem files
            if let Ok(content) = std::fs::read_to_string(path) {
                let normalized = content
                    .trim_start_matches('\u{FEFF}')
                    .replace("\r\n", "\n");
                if let Ok(key) = decode_secret_key(normalized.trim(), passphrase) {
                    return Ok(key);
                }
            }
            Err(format!(
                "개인키 로드 실패 ('{}'): {} (암호화된 키인 경우 암호문을 입력해 주세요)",
                trimmed, first_err
            ))
        }
    }
}

pub async fn run_ssh(
    req: ConnectRequest,
    mut cmd_rx: mpsc::UnboundedReceiver<ConnCmd>,
    sink: EventSink,
) -> Result<(), String> {
    let host = req.profile.host.trim().to_string();
    let port = req.profile.port;
    let username = if req.profile.username.trim().is_empty() {
        "root".to_string()
    } else {
        req.profile.username.trim().to_string()
    };

    let keepalive_secs = req.profile.effective_keepalive_secs();
    let mut cfg = client::Config::default();
    cfg.inactivity_timeout = None;
    cfg.window_size = 4 * 1024 * 1024;
    cfg.maximum_packet_size = 65536;
    cfg.nodelay = true;
    if let Some(secs) = keepalive_secs {
        cfg.keepalive_interval = Some(Duration::from_secs(secs as u64));
        cfg.keepalive_max = 3;
    } else {
        cfg.keepalive_interval = None;
    }
    let config = Arc::new(cfg);

    let handler = SshClientHandler {
        tab_id: req.tab_id,
        sink: sink.clone(),
    };

    let mut session = tokio::time::timeout(
        Duration::from_secs(15),
        client::connect(config, (host.as_str(), port), handler),
    )
    .await
    .map_err(|_| format!("SSH connection timed out: {}:{}", host, port))?
    .map_err(|e| format!("SSH connect failed ({}:{}): {}", host, port, e))?;

    // Authenticate
    let authed = match req.profile.auth_method {
        AuthMethod::PrivateKey => {
            let passphrase = if req.password.is_empty() {
                None
            } else {
                Some(req.password.as_str())
            };
            let key_pair = load_private_key_file(&req.profile.private_key_path, passphrase)?;
            let is_rsa = key_pair.algorithm().is_rsa();
            let key_arc = Arc::new(key_pair);

            let best_hash = session
                .best_supported_rsa_hash()
                .await
                .map_err(|e| format!("SSH hash negotiation failed: {}", e))?
                .flatten();

            // Try negotiated RSA hash first (required for Amazon Linux 2023 / OpenSSH 8.8+)
            let first_alg = if is_rsa {
                best_hash.or(Some(HashAlg::Sha256))
            } else {
                None
            };
            let res = session
                .authenticate_publickey(
                    &username,
                    PrivateKeyWithHashAlg::new(Arc::clone(&key_arc), first_alg),
                )
                .await
                .map_err(|e| format!("Public key auth error: {}", e))?;

            if res.success() {
                true
            } else if is_rsa && first_alg.is_some() {
                // Fallback to legacy ssh-rsa (SHA-1) for older Linux servers
                let fallback = session
                    .authenticate_publickey(
                        &username,
                        PrivateKeyWithHashAlg::new(key_arc, None),
                    )
                    .await
                    .map_err(|e| format!("Public key fallback auth error: {}", e))?;
                fallback.success()
            } else {
                false
            }
        }
        AuthMethod::Password => {
            let pw_res = session
                .authenticate_password(&username, &req.password)
                .await
                .map_err(|e| format!("Password auth error: {}", e))?;
            if pw_res.success() {
                true
            } else {
                // Fallback to keyboard-interactive (commonly used by PAM on Linux)
                try_keyboard_interactive(&mut session, &username, &req.password).await?
            }
        }
    };

    if !authed {
        let _ = session
            .disconnect(Disconnect::ByApplication, "", "en")
            .await;
        return Err(format!(
            "SSH authentication failed for user '{}' at {}:{}",
            username, host, port
        ));
    }

    let mut channel = session
        .channel_open_session()
        .await
        .map_err(|e| format!("Failed to open SSH session channel: {}", e))?;

    let term_type = if req.profile.term_type.trim().is_empty() {
        "xterm-256color"
    } else {
        req.profile.term_type.trim()
    };

    channel
        .request_pty(
            true,
            term_type,
            req.cols as u32,
            req.rows as u32,
            0,
            0,
            &[],
        )
        .await
        .map_err(|e| format!("Failed to request PTY: {}", e))?;

    channel
        .request_shell(true)
        .await
        .map_err(|e| format!("Failed to start remote shell: {}", e))?;

    let ka_label = match keepalive_secs {
        Some(s) => format!("Keepalive {}s", s),
        None => "Keepalive OFF".to_string(),
    };
    let auth_label = match req.profile.auth_method {
        AuthMethod::PrivateKey => "Key",
        AuthMethod::Password => "Password",
    };
    sink.emit(
        req.tab_id,
        ConnEvent::Connected(format!(
            "SSH ({}) connected to {}@{}:{} [{}]",
            auth_label, username, host, port, ka_label
        )),
    );

    let mut exit_code: Option<u32> = None;

    loop {
        tokio::select! {
            msg = channel.wait() => {
                match msg {
                    Some(ChannelMsg::Data { data }) => {
                        sink.emit(req.tab_id, ConnEvent::Data(data.to_vec()));
                    }
                    Some(ChannelMsg::ExtendedData { data, .. }) => {
                        sink.emit(req.tab_id, ConnEvent::Data(data.to_vec()));
                    }
                    Some(ChannelMsg::ExitStatus { exit_status }) => {
                        exit_code = Some(exit_status);
                    }
                    Some(ChannelMsg::Eof) | Some(ChannelMsg::Close) | None => {
                        let msg = match exit_code {
                            Some(code) => format!("SSH session closed (exit status {}).", code),
                            None => "SSH session closed.".to_string(),
                        };
                        sink.emit(req.tab_id, ConnEvent::Disconnected(msg));
                        break;
                    }
                    _ => {}
                }
            }
            cmd = cmd_rx.recv() => {
                match cmd {
                    Some(ConnCmd::Send(bytes)) => {
                        if let Err(e) = channel.data(&bytes[..]).await {
                            return Err(format!("SSH send error: {}", e));
                        }
                    }
                    Some(ConnCmd::Resize { cols, rows }) => {
                        let _ = channel.window_change(cols as u32, rows as u32, 0, 0).await;
                    }
                    Some(ConnCmd::Disconnect) | None => {
                        let _ = channel.eof().await;
                        let _ = session.disconnect(Disconnect::ByApplication, "", "en").await;
                        sink.emit(req.tab_id, ConnEvent::Disconnected("Disconnected.".to_string()));
                        break;
                    }
                }
            }
        }
    }

    Ok(())
}

async fn try_keyboard_interactive(
    session: &mut client::Handle<SshClientHandler>,
    username: &str,
    password: &str,
) -> Result<bool, String> {
    let mut resp = session
        .authenticate_keyboard_interactive_start(username, None)
        .await
        .map_err(|e| format!("Keyboard-interactive auth error: {}", e))?;

    loop {
        match resp {
            KeyboardInteractiveAuthResponse::Success => return Ok(true),
            KeyboardInteractiveAuthResponse::Failure { .. } => return Ok(false),
            KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. } => {
                let answers: Vec<String> = prompts.iter().map(|_| password.to_string()).collect();
                resp = session
                    .authenticate_keyboard_interactive_respond(answers)
                    .await
                    .map_err(|e| format!("Keyboard-interactive respond error: {}", e))?;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use russh::keys::ssh_key::private::Ed25519Keypair;
    use russh::keys::ssh_key::{Algorithm, LineEnding, PrivateKey as SshPrivateKey};

    #[test]
    fn load_pem_and_openssh_keys() {
        let dir = std::env::temp_dir().join("start_ssh_key_test");
        let _ = std::fs::create_dir_all(&dir);

        // Deterministic Ed25519 key encoded as OpenSSH PEM with CRLF + UTF-8 BOM
        let kp = Ed25519Keypair::from_seed(&[7u8; 32]);
        let key = SshPrivateKey::from(kp);
        let pem = key.to_openssh(LineEnding::CRLF).expect("encode openssh pem");
        let pem_path = dir.join("ssh-test.pem");
        let with_bom = format!("\u{FEFF}{}", pem.as_str());
        std::fs::write(&pem_path, with_bom).unwrap();

        let quoted = format!("\"{}\"", pem_path.display());
        let loaded = load_private_key_file(&quoted, None).expect("load ssh pem");
        assert_eq!(loaded.algorithm(), Algorithm::Ed25519);

        let missing = load_private_key_file("C:\\nonexistent_ssh_key.pem", None);
        assert!(missing.is_err());

        let _ = std::fs::remove_file(&pem_path);
    }
}
