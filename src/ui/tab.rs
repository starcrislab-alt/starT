use crate::logger::SessionLogger;
use crate::protocol::ConnCmd;
use crate::session::{default_log_dir, SessionProfile};
use crate::terminal::{Pos, Terminal};
use std::path::PathBuf;
use tokio::sync::mpsc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnStatus {
    Connecting,
    Connected,
    Disconnected,
    Error,
}

#[derive(Debug, Clone, Copy)]
pub struct Selection {
    pub anchor: Pos,
    pub end: Pos,
}

impl Selection {
    pub fn ordered(self) -> (Pos, Pos) {
        if (self.anchor.row, self.anchor.col) <= (self.end.row, self.end.col) {
            (self.anchor, self.end)
        } else {
            (self.end, self.anchor)
        }
    }

    pub fn contains(self, row: usize, col: usize) -> bool {
        let (s, e) = self.ordered();
        if row < s.row || row > e.row {
            return false;
        }
        if s.row == e.row {
            col >= s.col && col <= e.col
        } else if row == s.row {
            col >= s.col
        } else if row == e.row {
            col <= e.col
        } else {
            true
        }
    }
}

pub struct Tab {
    pub id: u64,
    pub profile: SessionProfile,
    pub runtime_password: String,
    pub terminal: Terminal,
    pub logger: SessionLogger,
    pub status: ConnStatus,
    pub status_text: String,
    pub cmd_tx: Option<mpsc::UnboundedSender<ConnCmd>>,
    /// 0 = bottom (live view), >0 = scrolled up by N lines into scrollback
    pub scroll_offset: usize,
    pub selection: Option<Selection>,
}

impl Tab {
    pub fn new(
        id: u64,
        profile: SessionProfile,
        runtime_password: String,
        cols: usize,
        rows: usize,
        scrollback: usize,
    ) -> Self {
        let status_text = format!(
            "Connecting ({}) to {}:{}...",
            profile.protocol.label(),
            profile.host,
            profile.port
        );
        Self {
            id,
            profile,
            runtime_password,
            terminal: Terminal::new(cols, rows, scrollback),
            logger: SessionLogger::new(),
            status: ConnStatus::Connecting,
            status_text,
            cmd_tx: None,
            scroll_offset: 0,
            selection: None,
        }
    }

    pub fn title(&self) -> String {
        let t = self.terminal.state().title.trim();
        if !t.is_empty() {
            t.to_string()
        } else {
            self.profile.display_title()
        }
    }

    pub fn send_bytes(&self, data: Vec<u8>) {
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(ConnCmd::Send(data));
        }
    }

    pub fn send_resize(&self, cols: u16, rows: u16) {
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(ConnCmd::Resize { cols, rows });
        }
    }

    pub fn disconnect(&mut self) {
        if let Some(tx) = self.cmd_tx.take() {
            let _ = tx.send(ConnCmd::Disconnect);
        }
    }

    pub fn clamp_scroll(&mut self) {
        let max_scroll = self.terminal.state().scrollback_len();
        if self.scroll_offset > max_scroll {
            self.scroll_offset = max_scroll;
        }
    }

    pub fn toggle_logging(&mut self, err_prefix: &str) -> Result<Option<PathBuf>, String> {
        if self.logger.is_active() {
            self.logger.stop();
            Ok(None)
        } else {
            let dir = if self.profile.log_dir.trim().is_empty() {
                default_log_dir()
            } else {
                PathBuf::from(self.profile.log_dir.trim())
            };
            self.logger
                .start(&dir, &self.profile.display_title(), &self.profile.host, true)
                .map(Some)
                .map_err(|e| format!("{}: {}", err_prefix, e))
        }
    }
}
