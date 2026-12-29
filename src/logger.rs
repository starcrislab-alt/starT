use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StripState {
    Normal,
    Esc,
    Csi,
    Osc,
    OscEsc,
}

pub struct SessionLogger {
    writer: Option<BufWriter<File>>,
    path: Option<PathBuf>,
    strip_ansi: bool,
    state: StripState,
    bytes_written: u64,
    unflushed_bytes: usize,
    scratch: Vec<u8>,
}

impl SessionLogger {
    pub fn new() -> Self {
        Self {
            writer: None,
            path: None,
            strip_ansi: true,
            state: StripState::Normal,
            bytes_written: 0,
            unflushed_bytes: 0,
            scratch: Vec::new(),
        }
    }

    pub fn is_active(&self) -> bool {
        self.writer.is_some()
    }

    pub fn current_path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn bytes_written(&self) -> u64 {
        self.bytes_written
    }

    pub fn start(
        &mut self,
        dir: &Path,
        session_name: &str,
        host: &str,
        strip_ansi: bool,
    ) -> io::Result<PathBuf> {
        self.stop();
        fs::create_dir_all(dir)?;

        let ts = local_timestamp_filename();
        let safe_name = sanitize_filename(if session_name.trim().is_empty() {
            host
        } else {
            session_name
        });
        let filename = format!("{}_{}.log", safe_name, ts);
        let full_path = dir.join(filename);

        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&full_path)?;
        let mut writer = BufWriter::with_capacity(64 * 1024, file);
        let header = format!(
            "=== StarT Session Log: {} ({}) started at {} ===\r\n",
            session_name,
            host,
            local_timestamp_display()
        );
        writer.write_all(header.as_bytes())?;
        writer.flush()?;

        self.writer = Some(writer);
        self.path = Some(full_path.clone());
        self.strip_ansi = strip_ansi;
        self.state = StripState::Normal;
        self.bytes_written = header.len() as u64;
        self.unflushed_bytes = 0;
        Ok(full_path)
    }

    pub fn flush(&mut self) {
        if let Some(w) = self.writer.as_mut() {
            if self.unflushed_bytes > 0 {
                let _ = w.flush();
                self.unflushed_bytes = 0;
            }
        }
    }

    pub fn stop(&mut self) {
        if let Some(mut w) = self.writer.take() {
            let footer = format!(
                "\r\n=== StarT Session Log ended at {} ===\r\n",
                local_timestamp_display()
            );
            let _ = w.write_all(footer.as_bytes());
            let _ = w.flush();
        }
        self.path = None;
        self.state = StripState::Normal;
        self.unflushed_bytes = 0;
    }

    pub fn write_bytes(&mut self, data: &[u8]) {
        let Some(writer) = self.writer.as_mut() else {
            return;
        };

        if !self.strip_ansi {
            if writer.write_all(data).is_ok() {
                self.bytes_written += data.len() as u64;
                self.unflushed_bytes += data.len();
                if self.unflushed_bytes >= 32 * 1024 {
                    let _ = writer.flush();
                    self.unflushed_bytes = 0;
                }
            }
            return;
        }

        // Fast path: no ESC/NUL/BEL in normal state -> write directly without copying
        if self.state == StripState::Normal
            && !data.iter().any(|&b| b == 0x1B || b == 0x00 || b == 0x07)
        {
            if writer.write_all(data).is_ok() {
                self.bytes_written += data.len() as u64;
                self.unflushed_bytes += data.len();
                if self.unflushed_bytes >= 32 * 1024 {
                    let _ = writer.flush();
                    self.unflushed_bytes = 0;
                }
            }
            return;
        }

        self.scratch.clear();
        if self.scratch.capacity() < data.len() {
            self.scratch.reserve(data.len() - self.scratch.capacity());
        }
        for &b in data {
            match self.state {
                StripState::Normal => match b {
                    0x1B => self.state = StripState::Esc,
                    0x00 | 0x07 => {} // ignore NUL & BEL
                    _ => self.scratch.push(b),
                },
                StripState::Esc => match b {
                    b'[' => self.state = StripState::Csi,
                    b']' => self.state = StripState::Osc,
                    b'(' | b')' | b'*' | b'+' => {
                        self.state = StripState::Esc;
                    }
                    _ => self.state = StripState::Normal,
                },
                StripState::Csi => {
                    if (0x40..=0x7E).contains(&b) {
                        self.state = StripState::Normal;
                    }
                }
                StripState::Osc => match b {
                    0x07 => self.state = StripState::Normal,
                    0x1B => self.state = StripState::OscEsc,
                    _ => {}
                },
                StripState::OscEsc => {
                    if b == b'\\' {
                        self.state = StripState::Normal;
                    } else {
                        self.state = StripState::Osc;
                    }
                }
            }
        }

        if !self.scratch.is_empty() && writer.write_all(&self.scratch).is_ok() {
            let n = self.scratch.len();
            self.bytes_written += n as u64;
            self.unflushed_bytes += n;
            if self.unflushed_bytes >= 32 * 1024 {
                let _ = writer.flush();
                self.unflushed_bytes = 0;
            }
        }
    }
}

impl Drop for SessionLogger {
    fn drop(&mut self) {
        self.stop();
    }
}

fn get_local_time() -> SYSTEMTIME {
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };
    st
}

pub fn local_timestamp_filename() -> String {
    let st = get_local_time();
    format!(
        "{:04}{:02}{:02}_{:02}{:02}{:02}",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
    )
}

pub fn local_timestamp_display() -> String {
    let st = get_local_time();
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
    )
}

fn sanitize_filename(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() {
        s = "session".to_string();
    }
    if s.len() > 48 {
        s.truncate(48);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_ansi_sequences() {
        let dir = std::env::temp_dir().join("start_logger_test");
        let mut logger = SessionLogger::new();
        let path = logger.start(&dir, "test", "127.0.0.1", true).unwrap();
        logger.write_bytes(b"\x1b[32mhello\x1b[0m \x1b]0;title\x07world\r\n");
        logger.stop();
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("hello world\r\n"));
        assert!(!content.contains("\x1b[32m"));
        let _ = fs::remove_file(&path);
    }
}
