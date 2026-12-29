use crate::protocol::{ConnCmd, ConnEvent, ConnectRequest, EventSink};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;

const IAC: u8 = 255;
const DONT: u8 = 254;
const DO: u8 = 253;
const WONT: u8 = 252;
const WILL: u8 = 251;
const SB: u8 = 250;
const NOP: u8 = 241;
const SE: u8 = 240;

const OPT_ECHO: u8 = 1;
const OPT_SGA: u8 = 3;
const OPT_TTYPE: u8 = 24;
const OPT_NAWS: u8 = 31;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParseState {
    Data,
    Iac,
    Will,
    Wont,
    Do,
    Dont,
    Sb,
    SbIac,
}

pub struct TelnetParser {
    state: ParseState,
    sb_buf: Vec<u8>,
    pub naws_enabled: bool,
    term_type: String,
    cols: u16,
    rows: u16,
}

impl TelnetParser {
    pub fn new(term_type: String, cols: u16, rows: u16) -> Self {
        Self {
            state: ParseState::Data,
            sb_buf: Vec::new(),
            naws_enabled: false,
            term_type,
            cols,
            rows,
        }
    }

    pub fn update_size(&mut self, cols: u16, rows: u16) -> Option<Vec<u8>> {
        self.cols = cols;
        self.rows = rows;
        if self.naws_enabled {
            Some(build_naws(cols, rows))
        } else {
            None
        }
    }

    /// Parses incoming stream bytes. Returns (terminal_payload, telnet_replies).
    pub fn parse(&mut self, input: &[u8]) -> (Vec<u8>, Vec<u8>) {
        // Fast path: 99%+ of Telnet bulk output contains no IAC (0xFF) byte
        if self.state == ParseState::Data && !input.contains(&IAC) {
            return (input.to_vec(), Vec::new());
        }

        let mut payload = Vec::with_capacity(input.len());
        let mut reply = Vec::new();

        for &b in input {
            match self.state {
                ParseState::Data => {
                    if b == IAC {
                        self.state = ParseState::Iac;
                    } else {
                        payload.push(b);
                    }
                }
                ParseState::Iac => match b {
                    IAC => {
                        payload.push(IAC);
                        self.state = ParseState::Data;
                    }
                    WILL => self.state = ParseState::Will,
                    WONT => self.state = ParseState::Wont,
                    DO => self.state = ParseState::Do,
                    DONT => self.state = ParseState::Dont,
                    SB => {
                        self.sb_buf.clear();
                        self.state = ParseState::Sb;
                    }
                    _ => {
                        // NOP, DM, BRK, IP, AO, AYT, EC, EL, GA, etc.
                        self.state = ParseState::Data;
                    }
                },
                ParseState::Will => {
                    match b {
                        OPT_ECHO | OPT_SGA => {
                            reply.extend_from_slice(&[IAC, DO, b]);
                        }
                        _ => {
                            reply.extend_from_slice(&[IAC, DONT, b]);
                        }
                    }
                    self.state = ParseState::Data;
                }
                ParseState::Wont => {
                    reply.extend_from_slice(&[IAC, DONT, b]);
                    self.state = ParseState::Data;
                }
                ParseState::Do => {
                    match b {
                        OPT_SGA | OPT_TTYPE => {
                            reply.extend_from_slice(&[IAC, WILL, b]);
                        }
                        OPT_NAWS => {
                            self.naws_enabled = true;
                            reply.extend_from_slice(&[IAC, WILL, OPT_NAWS]);
                            reply.extend_from_slice(&build_naws(self.cols, self.rows));
                        }
                        _ => {
                            reply.extend_from_slice(&[IAC, WONT, b]);
                        }
                    }
                    self.state = ParseState::Data;
                }
                ParseState::Dont => {
                    if b == OPT_NAWS {
                        self.naws_enabled = false;
                    }
                    reply.extend_from_slice(&[IAC, WONT, b]);
                    self.state = ParseState::Data;
                }
                ParseState::Sb => {
                    if b == IAC {
                        self.state = ParseState::SbIac;
                    } else if self.sb_buf.len() < 256 {
                        self.sb_buf.push(b);
                    }
                }
                ParseState::SbIac => {
                    if b == SE {
                        self.handle_subnegotiation(&mut reply);
                        self.sb_buf.clear();
                        self.state = ParseState::Data;
                    } else if b == IAC {
                        if self.sb_buf.len() < 256 {
                            self.sb_buf.push(IAC);
                        }
                        self.state = ParseState::Sb;
                    } else {
                        self.sb_buf.clear();
                        self.state = ParseState::Data;
                    }
                }
            }
        }

        (payload, reply)
    }

    fn handle_subnegotiation(&self, reply: &mut Vec<u8>) {
        // TTYPE SEND: [24, 1] -> reply IAC SB 24 0 <term_type> IAC SE
        if self.sb_buf.len() >= 2 && self.sb_buf[0] == OPT_TTYPE && self.sb_buf[1] == 1 {
            reply.extend_from_slice(&[IAC, SB, OPT_TTYPE, 0]);
            for &b in self.term_type.as_bytes() {
                if b == IAC {
                    reply.push(IAC);
                }
                reply.push(b);
            }
            reply.extend_from_slice(&[IAC, SE]);
        }
    }
}

pub fn escape_telnet_out(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for &b in data {
        out.push(b);
        if b == IAC {
            out.push(IAC);
        }
    }
    out
}

fn build_naws(cols: u16, rows: u16) -> Vec<u8> {
    let mut out = vec![IAC, SB, OPT_NAWS];
    for b in [
        (cols >> 8) as u8,
        (cols & 0xFF) as u8,
        (rows >> 8) as u8,
        (rows & 0xFF) as u8,
    ] {
        out.push(b);
        if b == IAC {
            out.push(IAC);
        }
    }
    out.extend_from_slice(&[IAC, SE]);
    out
}

pub async fn run_telnet(
    req: ConnectRequest,
    mut cmd_rx: mpsc::UnboundedReceiver<ConnCmd>,
    sink: EventSink,
) -> Result<(), String> {
    let addr = format!("{}:{}", req.profile.host.trim(), req.profile.port);
    let stream = tokio::time::timeout(Duration::from_secs(15), TcpStream::connect(&addr))
        .await
        .map_err(|_| format!("Connection timed out: {}", addr))?
        .map_err(|e| format!("Telnet connect failed ({}): {}", addr, e))?;

    let _ = stream.set_nodelay(true);
    let (mut reader, mut writer) = stream.into_split();

    let keepalive_secs = req.profile.effective_keepalive_secs();
    let ka_label = match keepalive_secs {
        Some(s) => format!("Keepalive {}s", s),
        None => "Keepalive OFF".to_string(),
    };
    sink.emit(
        req.tab_id,
        ConnEvent::Connected(format!("Telnet connected to {} [{}]", addr, ka_label)),
    );

    let term_type = if req.profile.term_type.trim().is_empty() {
        "xterm-256color".to_string()
    } else {
        req.profile.term_type.clone()
    };
    let mut parser = TelnetParser::new(term_type, req.cols, req.rows);
    let mut buf = vec![0u8; 64 * 1024];

    let mut ka_timer = keepalive_secs.map(|s| {
        let mut iv = tokio::time::interval(Duration::from_secs(s as u64));
        iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        iv
    });
    if let Some(iv) = ka_timer.as_mut() {
        // Skip the immediate first tick so keepalive fires after the full interval
        iv.tick().await;
    }

    loop {
        tokio::select! {
            read_res = reader.read(&mut buf) => {
                match read_res {
                    Ok(0) => {
                        sink.emit(req.tab_id, ConnEvent::Disconnected("Remote host closed connection.".to_string()));
                        break;
                    }
                    Ok(n) => {
                        let (payload, reply) = parser.parse(&buf[..n]);
                        if !reply.is_empty() {
                            if let Err(e) = writer.write_all(&reply).await {
                                return Err(format!("Telnet write failed: {}", e));
                            }
                        }
                        if !payload.is_empty() {
                            sink.emit(req.tab_id, ConnEvent::Data(payload));
                        }
                    }
                    Err(e) => {
                        return Err(format!("Telnet read error: {}", e));
                    }
                }
            }
            _ = async {
                match ka_timer.as_mut() {
                    Some(iv) => { iv.tick().await; }
                    None => std::future::pending::<()>().await,
                }
            } => {
                // RFC 854 Telnet NOP keepalive packet
                if let Err(e) = writer.write_all(&[IAC, NOP]).await {
                    return Err(format!("Telnet keepalive failed: {}", e));
                }
            }
            cmd = cmd_rx.recv() => {
                match cmd {
                    Some(ConnCmd::Send(bytes)) => {
                        let escaped = escape_telnet_out(&bytes);
                        if let Err(e) = writer.write_all(&escaped).await {
                            return Err(format!("Telnet write error: {}", e));
                        }
                    }
                    Some(ConnCmd::Resize { cols, rows }) => {
                        if let Some(naws) = parser.update_size(cols, rows) {
                            let _ = writer.write_all(&naws).await;
                        }
                    }
                    Some(ConnCmd::Disconnect) | None => {
                        let _ = writer.shutdown().await;
                        sink.emit(req.tab_id, ConnEvent::Disconnected("Disconnected.".to_string()));
                        break;
                    }
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telnet_naws_and_ttype_negotiation() {
        let mut p = TelnetParser::new("xterm-256color".to_string(), 100, 30);
        // Server requests DO NAWS, DO TTYPE, WILL ECHO, then sends "login: "
        let input = [
            IAC, DO, OPT_NAWS,
            IAC, DO, OPT_TTYPE,
            IAC, WILL, OPT_ECHO,
            IAC, SB, OPT_TTYPE, 1, IAC, SE,
            b'l', b'o', b'g', b'i', b'n', b':', b' ',
        ];
        let (payload, reply) = p.parse(&input);
        assert_eq!(payload, b"login: ");
        assert!(p.naws_enabled);
        // Reply must include WILL NAWS, NAWS dimensions (100x30), WILL TTYPE, DO ECHO, and TTYPE IS xterm-256color
        assert!(reply.windows(3).any(|w| w == [IAC, WILL, OPT_NAWS]));
        assert!(reply.windows(9).any(|w| w == [IAC, SB, OPT_NAWS, 0, 100, 0, 30, IAC, SE]));
        assert!(reply.windows(3).any(|w| w == [IAC, WILL, OPT_TTYPE]));
        assert!(reply.windows(3).any(|w| w == [IAC, DO, OPT_ECHO]));
        assert!(reply.windows(14).any(|w| w == b"xterm-256color"));
    }

    #[test]
    fn telnet_iac_escaping() {
        assert_eq!(escape_telnet_out(&[1, IAC, 2]), vec![1, IAC, IAC, 2]);
        let mut p = TelnetParser::new("vt100".to_string(), 80, 24);
        let (payload, _) = p.parse(&[b'A', IAC, IAC, b'B']);
        assert_eq!(payload, vec![b'A', IAC, b'B']);
    }

    #[test]
    fn telnet_loopback_end_to_end() {
        use std::collections::VecDeque;
        use std::sync::{Arc, Mutex};
        use tokio::net::TcpListener;

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        rt.block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();

            let server = tokio::spawn(async move {
                let (mut sock, _) = listener.accept().await.unwrap();
                // Send Telnet negotiation + welcome banner
                sock.write_all(&[IAC, DO, OPT_NAWS, IAC, WILL, OPT_ECHO])
                    .await
                    .unwrap();
                sock.write_all(b"Welcome to Mock Linux\r\n").await.unwrap();
                let mut buf = [0u8; 256];
                let mut received = Vec::new();
                while let Ok(n) = sock.read(&mut buf).await {
                    if n == 0 {
                        break;
                    }
                    received.extend_from_slice(&buf[..n]);
                    if received.windows(5).any(|w| w == b"uname") {
                        sock.write_all(b"Linux starT 6.12\r\n").await.unwrap();
                        break;
                    }
                }
            });

            let events = Arc::new(Mutex::new(VecDeque::new()));
            let sink = EventSink::new_for_test(Arc::clone(&events));
            let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();

            let mut profile = crate::session::SessionProfile::default();
            profile.protocol = crate::session::Protocol::Telnet;
            profile.host = "127.0.0.1".to_string();
            profile.port = port;

            let req = ConnectRequest {
                tab_id: 1,
                profile,
                password: String::new(),
                cols: 80,
                rows: 24,
            };

            let client = tokio::spawn(run_telnet(req, cmd_rx, sink));
            tokio::time::sleep(Duration::from_millis(50)).await;
            let _ = cmd_tx.send(ConnCmd::Send(b"uname\r".to_vec()));
            tokio::time::sleep(Duration::from_millis(80)).await;
            let _ = cmd_tx.send(ConnCmd::Disconnect);

            let _ = client.await;
            let _ = server.await;

            let mut combined = String::new();
            for (_, ev) in events.lock().unwrap().iter() {
                if let ConnEvent::Data(b) = ev {
                    combined.push_str(&String::from_utf8_lossy(b));
                }
            }
            assert!(combined.contains("Welcome to Mock Linux"));
            assert!(combined.contains("Linux starT 6.12"));
        });
    }
}
