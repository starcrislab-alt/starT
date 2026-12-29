pub mod ssh;
pub mod telnet;

use crate::session::{Protocol, SessionProfile};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_APP_NET_EVENT: u32 = WM_APP + 1;

#[derive(Debug)]
pub enum ConnCmd {
    Send(Vec<u8>),
    Resize { cols: u16, rows: u16 },
    Disconnect,
}

#[derive(Debug)]
pub enum ConnEvent {
    Connected(String),
    Data(Vec<u8>),
    Disconnected(String),
    Error(String),
}

#[derive(Debug, Clone)]
pub struct ConnectRequest {
    pub tab_id: u64,
    pub profile: SessionProfile,
    pub password: String,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Clone)]
pub struct EventSink {
    queue: Arc<Mutex<VecDeque<(u64, ConnEvent)>>>,
    notified: Arc<AtomicBool>,
    hwnd: usize,
}

impl EventSink {
    #[cfg(test)]
    pub fn new_for_test(queue: Arc<Mutex<VecDeque<(u64, ConnEvent)>>>) -> Self {
        Self {
            queue,
            notified: Arc::new(AtomicBool::new(false)),
            hwnd: 0,
        }
    }

    pub fn emit(&self, tab_id: u64, event: ConnEvent) {
        if let Ok(mut q) = self.queue.lock() {
            // Coalesce consecutive Data chunks for the same tab to avoid VecDeque/event overhead
            if let ConnEvent::Data(ref bytes) = event {
                if let Some((last_id, ConnEvent::Data(last_bytes))) = q.back_mut() {
                    if *last_id == tab_id && last_bytes.len() < 256 * 1024 {
                        last_bytes.extend_from_slice(bytes);
                        drop(q);
                        self.notify_ui();
                        return;
                    }
                }
            }
            q.push_back((tab_id, event));
        }
        self.notify_ui();
    }

    #[inline]
    fn notify_ui(&self) {
        // Coalesce PostMessageW calls: at most 1 pending WM_APP_NET_EVENT in Win32 queue
        if self.hwnd != 0 && !self.notified.swap(true, Ordering::AcqRel) {
            unsafe {
                PostMessageW(self.hwnd as HWND, WM_APP_NET_EVENT, 0, 0);
            }
        }
    }
}

pub struct NetworkRuntime {
    spawn_tx: mpsc::UnboundedSender<(ConnectRequest, mpsc::UnboundedReceiver<ConnCmd>, EventSink)>,
    events: Arc<Mutex<VecDeque<(u64, ConnEvent)>>>,
    notified: Arc<AtomicBool>,
}

impl NetworkRuntime {
    pub fn new() -> Self {
        let (spawn_tx, mut spawn_rx) = mpsc::unbounded_channel::<(
            ConnectRequest,
            mpsc::UnboundedReceiver<ConnCmd>,
            EventSink,
        )>();
        let events = Arc::new(Mutex::new(VecDeque::with_capacity(64)));
        let notified = Arc::new(AtomicBool::new(false));

        std::thread::Builder::new()
            .name("start-net".to_string())
            .spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("failed to build tokio runtime");
                rt.block_on(async move {
                    while let Some((req, cmd_rx, sink)) = spawn_rx.recv().await {
                        tokio::spawn(async move {
                            let tab_id = req.tab_id;
                            let res = match req.profile.protocol {
                                Protocol::Telnet => telnet::run_telnet(req, cmd_rx, sink.clone()).await,
                                Protocol::Ssh => ssh::run_ssh(req, cmd_rx, sink.clone()).await,
                            };
                            if let Err(err) = res {
                                sink.emit(tab_id, ConnEvent::Error(err));
                            }
                        });
                    }
                });
            })
            .expect("failed to spawn network thread");

        Self {
            spawn_tx,
            events,
            notified,
        }
    }

    pub fn connect(
        &self,
        req: ConnectRequest,
        hwnd: HWND,
    ) -> mpsc::UnboundedSender<ConnCmd> {
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let sink = EventSink {
            queue: Arc::clone(&self.events),
            notified: Arc::clone(&self.notified),
            hwnd: hwnd as usize,
        };
        let _ = self.spawn_tx.send((req, cmd_rx, sink));
        cmd_tx
    }

    pub fn drain_events(&self) -> VecDeque<(u64, ConnEvent)> {
        // Clear notified flag BEFORE locking so any concurrent emit re-posts safely
        self.notified.store(false, Ordering::Release);
        if let Ok(mut q) = self.events.lock() {
            std::mem::take(&mut *q)
        } else {
            VecDeque::new()
        }
    }
}
