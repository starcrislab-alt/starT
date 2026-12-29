pub mod connect_dialog;
pub mod font_dialog;
pub mod tab;
pub mod theme;
pub mod win32_util;

use crate::i18n::{Lang, Strings};
use crate::protocol::{ConnEvent, ConnectRequest, NetworkRuntime, WM_APP_NET_EVENT};
use crate::session::{AppConfig, SessionProfile};
use crate::terminal::{
    Pos, FLAG_BOLD, FLAG_DIM, FLAG_HIDDEN, FLAG_INVERSE, FLAG_ITALIC, FLAG_STRIKE, FLAG_UNDERLINE,
    FLAG_WIDE_CONT,
};
use crate::ui::connect_dialog::show_connect_dialog;
use crate::ui::font_dialog::show_font_dialog;
use crate::ui::tab::{ConnStatus, Selection, Tab};
use crate::ui::win32_util::{
    get_clipboard_text, load_app_icons, scale_dpi, set_clipboard_text, to_wide,
};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, DeleteDC,
    DeleteObject, DrawTextW, Ellipse, EndPaint, ExtTextOutW, FillRect, GetDC, GetStockObject,
    GetTextMetricsW, InvalidateRect, LineTo, MoveToEx, ReleaseDC, SelectObject, SetBkColor,
    SetBkMode, SetDCBrushColor, SetDCPenColor, SetTextColor, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, DC_BRUSH, DC_PEN, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER,
    DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, ETO_CLIPPED,
    ETO_OPAQUE, FF_MODERN, FF_SWISS, FIXED_PITCH, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HBITMAP, HBRUSH,
    HDC, HFONT, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY, TEXTMETRICW, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::Ime::{
    ImmGetContext, ImmReleaseContext, ImmSetCompositionWindow, CFS_POINT, COMPOSITIONFORM,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END,
    VK_ESCAPE, VK_F1, VK_F12, VK_HOME, VK_INSERT, VK_LEFT, VK_MENU, VK_NEXT, VK_PRIOR, VK_RETURN,
    VK_RIGHT, VK_SHIFT, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetClientRect, GetCursorPos, GetMessageW, GetWindowLongPtrW, KillTimer, LoadCursorW,
    PostQuitMessage, RegisterClassExW, SetTimer, SetWindowLongPtrW, SetWindowTextW, ShowWindow,
    TrackPopupMenu, TranslateMessage, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT,
    GWLP_USERDATA, IDC_ARROW, IDC_IBEAM, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MSG,
    SW_SHOW, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_CHAR, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND,
    WM_IME_STARTCOMPOSITION, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONUP,
    WM_SETFOCUS, WM_SIZE, WM_SYSKEYDOWN, WM_TIMER, WNDCLASSEXW, WS_OVERLAPPEDWINDOW,
};

const WM_APP_OPEN_STARTUP_DIALOG: u32 = WM_APP + 2;
const TIMER_CURSOR_BLINK: usize = 1;
const TIMER_RENDER_COALESCE: usize = 2;
const FRAME_INTERVAL_MS: u64 = 8; // ~120 FPS render coalescing during high-speed bursts

const CMD_COPY: u32 = 2001;
const CMD_PASTE: u32 = 2002;
const CMD_LOG_TOGGLE: u32 = 2003;
const CMD_CLEAR: u32 = 2004;
const CMD_RECONNECT: u32 = 2005;
const CMD_NEW_CONN: u32 = 2006;
const CMD_FONT_SETTINGS: u32 = 2007;
const CMD_LANG_AUTO: u32 = 2100;
const CMD_LANG_KO: u32 = 2101;
const CMD_LANG_EN: u32 = 2102;
const CMD_LANG_JA: u32 = 2103;
const CMD_LANG_ZH: u32 = 2104;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TopAction {
    Language,
    Font,
    Sessions,
    Reconnect,
    ToggleLog,
    Copy,
    Paste,
}

#[derive(Clone, Copy)]
struct ActionBtn {
    action: TopAction,
    rect: RECT,
}

#[derive(Clone, Copy)]
struct TabHit {
    tab_rect: RECT,
    close_rect: RECT,
}

struct AppState {
    hwnd: HWND,
    dpi: u32,
    client_w: i32,
    client_h: i32,

    // Double-buffering & incremental rendering state
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    buf_w: i32,
    buf_h: i32,
    chrome_dirty: bool,
    term_full_dirty: bool,
    prev_cursor: Option<(usize, usize)>,
    prev_tab_id: u64,
    prev_scroll_offset: usize,
    last_paint: Instant,
    render_timer_armed: bool,
    run_utf16: Vec<u16>,
    run_dx: Vec<i32>,

    // Fonts & metrics
    font_regular: HFONT,
    font_bold: HFONT,
    font_italic: HFONT,
    font_ui: HFONT,
    font_ui_bold: HFONT,
    cell_w: i32,
    cell_h: i32,

    // App logic
    config: AppConfig,
    lang: Lang,
    net: NetworkRuntime,
    tabs: Vec<Tab>,
    active_tab: usize,
    next_tab_id: u64,

    // UI interaction state
    focused: bool,
    cursor_blink_on: bool,
    selecting: bool,
    dragging_scrollbar: bool,
    pending_surrogate: Option<u16>,
    hover_tab: Option<usize>,
    hover_close: Option<usize>,
    hover_plus: bool,
    hover_btn: Option<TopAction>,

    // Hit-test geometry updated each layout/paint
    tab_hits: Vec<TabHit>,
    plus_rect: RECT,
    action_btns: Vec<ActionBtn>,
    scrollbar_rect: RECT,
}

pub fn run_app(initial_profile: Option<SessionProfile>) {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let hinst: HINSTANCE = unsafe { GetModuleHandleW(null()) };
    let class_name = to_wide("StarTMainWindowClass");

    let (icon_big, icon_small) = load_app_icons(hinst);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
        lpfnWndProc: Some(main_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: icon_big,
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: icon_small,
    };
    unsafe {
        RegisterClassExW(&wc);
    }

    let config = AppConfig::load();
    let lang = Lang::from_config(&config.language);
    let net = NetworkRuntime::new();

    let title = to_wide(lang.strings().app_title);
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1120,
            720,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        )
    };
    if hwnd.is_null() {
        return;
    }

    unsafe {
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &dark as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );
    }

    let dpi = unsafe {
        let d = GetDpiForWindow(hwnd);
        if d == 0 { 96 } else { d }
    };
    let mut rc: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(hwnd, &mut rc) };

    let mut app = Box::new(AppState {
        hwnd,
        dpi,
        client_w: (rc.right - rc.left).max(1),
        client_h: (rc.bottom - rc.top).max(1),
        mem_dc: null_mut(),
        mem_bmp: null_mut(),
        buf_w: 0,
        buf_h: 0,
        chrome_dirty: true,
        term_full_dirty: true,
        prev_cursor: None,
        prev_tab_id: 0,
        prev_scroll_offset: 0,
        last_paint: Instant::now() - Duration::from_secs(1),
        render_timer_armed: false,
        run_utf16: Vec::with_capacity(512),
        run_dx: Vec::with_capacity(512),
        font_regular: null_mut(),
        font_bold: null_mut(),
        font_italic: null_mut(),
        font_ui: null_mut(),
        font_ui_bold: null_mut(),
        cell_w: 9,
        cell_h: 18,
        config,
        lang,
        net,
        tabs: Vec::new(),
        active_tab: 0,
        next_tab_id: 1,
        focused: true,
        cursor_blink_on: true,
        selecting: false,
        dragging_scrollbar: false,
        pending_surrogate: None,
        hover_tab: None,
        hover_close: None,
        hover_plus: false,
        hover_btn: None,
        tab_hits: Vec::new(),
        plus_rect: empty_rect(),
        action_btns: Vec::new(),
        scrollbar_rect: empty_rect(),
    });

    app.rebuild_fonts();
    let app_ptr = &mut *app as *mut AppState;

    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, app_ptr as isize);
        SetTimer(hwnd, TIMER_CURSOR_BLINK, 530, None);
        ShowWindow(hwnd, SW_SHOW);
    }

    if let Some(profile) = initial_profile {
        let pw = profile.get_password_plain();
        app.open_new_tab(profile, pw);
    } else {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                hwnd,
                WM_APP_OPEN_STARTUP_DIALOG,
                0,
                0,
            );
        }
    }

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        let ret = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
        if ret <= 0 {
            break;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    unsafe {
        KillTimer(hwnd, TIMER_CURSOR_BLINK);
        KillTimer(hwnd, TIMER_RENDER_COALESCE);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
    }
    app.cleanup_gdi();
}

impl AppState {
    fn tr(&self) -> &'static Strings {
        self.lang.strings()
    }

    fn set_language_pref(&mut self, pref: &str) {
        self.config.language = pref.to_string();
        let _ = self.config.save();
        self.lang = Lang::from_config(&self.config.language);
        self.rebuild_fonts();
        self.update_window_title();
        self.invalidate();
    }

    fn s(&self, px: i32) -> i32 {
        scale_dpi(px, self.dpi)
    }

    fn top_bar_h(&self) -> i32 {
        self.s(36)
    }

    fn status_bar_h(&self) -> i32 {
        self.s(24)
    }

    fn pad_x(&self) -> i32 {
        self.s(8)
    }

    fn pad_y(&self) -> i32 {
        self.s(6)
    }

    fn scrollbar_w(&self) -> i32 {
        self.s(10)
    }

    fn term_rect(&self) -> RECT {
        let top = self.top_bar_h();
        let bottom = (self.client_h - self.status_bar_h()).max(top + 1);
        RECT {
            left: 0,
            top,
            right: (self.client_w - self.scrollbar_w()).max(1),
            bottom,
        }
    }

    fn grid_dims(&self) -> (usize, usize) {
        let tr = self.term_rect();
        let avail_w = (tr.right - tr.left - self.pad_x() * 2).max(self.cell_w * 2);
        let avail_h = (tr.bottom - tr.top - self.pad_y() * 2).max(self.cell_h);
        let cols = (avail_w / self.cell_w).max(10) as usize;
        let rows = (avail_h / self.cell_h).max(4) as usize;
        (cols, rows)
    }

    fn rebuild_fonts(&mut self) {
        unsafe {
            for f in [
                self.font_regular,
                self.font_bold,
                self.font_italic,
                self.font_ui,
                self.font_ui_bold,
            ] {
                if !f.is_null() {
                    DeleteObject(f as _);
                }
            }
        }

        let term_px = -((self.config.font_size * self.dpi as i32 + 36) / 72);
        let face = to_wide(&self.config.font_name);
        let ui_face = to_wide(self.lang.ui_font_name());

        unsafe {
            self.font_regular = CreateFontW(
                term_px,
                0,
                0,
                0,
                FW_NORMAL as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (FIXED_PITCH | FF_MODERN) as u32,
                face.as_ptr(),
            );
            self.font_bold = CreateFontW(
                term_px,
                0,
                0,
                0,
                FW_BOLD as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (FIXED_PITCH | FF_MODERN) as u32,
                face.as_ptr(),
            );
            self.font_italic = CreateFontW(
                term_px,
                0,
                0,
                0,
                FW_NORMAL as i32,
                1,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (FIXED_PITCH | FF_MODERN) as u32,
                face.as_ptr(),
            );

            let ui_px = -self.s(13);
            self.font_ui = CreateFontW(
                ui_px,
                0,
                0,
                0,
                FW_NORMAL as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (DEFAULT_PITCH | FF_SWISS) as u32,
                ui_face.as_ptr(),
            );
            self.font_ui_bold = CreateFontW(
                ui_px,
                0,
                0,
                0,
                FW_SEMIBOLD as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (DEFAULT_PITCH | FF_SWISS) as u32,
                ui_face.as_ptr(),
            );

            let hdc = GetDC(self.hwnd);
            let old = SelectObject(hdc, self.font_regular as _);
            let mut tm: TEXTMETRICW = std::mem::zeroed();
            GetTextMetricsW(hdc, &mut tm);
            SelectObject(hdc, old);
            ReleaseDC(self.hwnd, hdc);

            self.cell_w = tm.tmAveCharWidth.max(6);
            self.cell_h = (tm.tmHeight + tm.tmExternalLeading).max(12);
        }

        self.resize_all_tabs();
    }

    fn ensure_backbuffer(&mut self, hdc: HDC) {
        let w = self.client_w.max(1);
        let h = self.client_h.max(1);
        if !self.mem_dc.is_null() && self.buf_w == w && self.buf_h == h {
            return;
        }
        unsafe {
            if !self.mem_bmp.is_null() {
                DeleteObject(self.mem_bmp as _);
                self.mem_bmp = null_mut();
            }
            if self.mem_dc.is_null() {
                self.mem_dc = CreateCompatibleDC(hdc);
            }
            self.mem_bmp = CreateCompatibleBitmap(hdc, w, h);
            SelectObject(self.mem_dc, self.mem_bmp as _);
            self.buf_w = w;
            self.buf_h = h;
            self.chrome_dirty = true;
            self.term_full_dirty = true;
        }
    }

    fn cleanup_gdi(&mut self) {
        unsafe {
            if !self.mem_bmp.is_null() {
                DeleteObject(self.mem_bmp as _);
                self.mem_bmp = null_mut();
            }
            if !self.mem_dc.is_null() {
                DeleteDC(self.mem_dc);
                self.mem_dc = null_mut();
            }
            for f in [
                self.font_regular,
                self.font_bold,
                self.font_italic,
                self.font_ui,
                self.font_ui_bold,
            ] {
                if !f.is_null() {
                    DeleteObject(f as _);
                }
            }
        }
    }

    fn invalidate(&mut self) {
        self.chrome_dirty = true;
        self.term_full_dirty = true;
        unsafe {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }

    fn invalidate_chrome(&mut self) {
        self.chrome_dirty = true;
        unsafe {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }

    fn invalidate_term_incremental(&mut self) {
        let tr = self.term_rect();
        unsafe {
            InvalidateRect(self.hwnd, &tr, 0);
        }
    }

    fn schedule_net_repaint(&mut self, chrome_changed: bool) {
        if chrome_changed {
            self.chrome_dirty = true;
        }
        // Instant 0ms paint when idle; coalesce to ~120 FPS (8ms) during high-throughput bursts
        if self.last_paint.elapsed() >= Duration::from_millis(FRAME_INTERVAL_MS) {
            if self.render_timer_armed {
                unsafe { KillTimer(self.hwnd, TIMER_RENDER_COALESCE) };
                self.render_timer_armed = false;
            }
            if chrome_changed {
                unsafe { InvalidateRect(self.hwnd, null(), 0) };
            } else {
                let mut r = self.term_rect();
                r.right = self.client_w; // include scrollbar
                unsafe { InvalidateRect(self.hwnd, &r, 0) };
            }
        } else if !self.render_timer_armed {
            self.render_timer_armed = true;
            unsafe {
                SetTimer(self.hwnd, TIMER_RENDER_COALESCE, FRAME_INTERVAL_MS as u32, None);
            }
        }
    }

    fn current_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active_tab)
    }

    fn current_tab_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.get_mut(self.active_tab)
    }

    fn update_window_title(&self) {
        let title = if let Some(tab) = self.current_tab() {
            format!(
                "{} [{}] - StarT",
                tab.title(),
                tab.profile.protocol.label()
            )
        } else {
            self.tr().app_title.to_string()
        };
        let wide = to_wide(&title);
        unsafe {
            SetWindowTextW(self.hwnd, wide.as_ptr());
        }
    }

    fn open_connect_dialog(&mut self) {
        if let Some(res) = show_connect_dialog(self.hwnd, &mut self.config) {
            self.open_new_tab(res.profile, res.password);
        }
        self.invalidate();
    }

    fn open_new_tab(&mut self, profile: SessionProfile, password: String) {
        let (cols, rows) = self.grid_dims();
        let tab_id = self.next_tab_id;
        self.next_tab_id += 1;

        let mut tab = Tab::new(
            tab_id,
            profile.clone(),
            password.clone(),
            cols,
            rows,
            self.config.scrollback_lines,
        );

        let welcome = format!(
            "\x1b[36m[StarT]\x1b[0m Connecting ({}) to {}:{}...\r\n",
            profile.protocol.label(),
            profile.host,
            profile.port
        );
        tab.terminal.write_local_message(&welcome);

        if profile.auto_log {
            if let Ok(Some(path)) = tab.toggle_logging(self.tr().err_log_create) {
                let msg = format!(
                    "\x1b[33m[Log]\x1b[0m Recording to {}\r\n",
                    path.display()
                );
                tab.terminal.write_local_message(&msg);
            }
        }

        let req = ConnectRequest {
            tab_id,
            profile,
            password,
            cols: cols as u16,
            rows: rows as u16,
        };
        let tx = self.net.connect(req, self.hwnd);
        tab.cmd_tx = Some(tx);

        self.tabs.push(tab);
        self.active_tab = self.tabs.len() - 1;
        self.update_window_title();
        self.invalidate();
    }

    fn reconnect_active_tab(&mut self) {
        let (cols, rows) = self.grid_dims();
        let Some(tab) = self.tabs.get_mut(self.active_tab) else {
            return;
        };
        tab.disconnect();
        let tab_id = tab.id;
        let profile = tab.profile.clone();
        let password = tab.runtime_password.clone();

        tab.status = ConnStatus::Connecting;
        tab.status_text = format!(
            "Reconnecting ({}) to {}:{}...",
            profile.protocol.label(),
            profile.host,
            profile.port
        );
        tab.scroll_offset = 0;
        let msg = format!(
            "\r\n\x1b[36m[StarT]\x1b[0m Reconnecting ({}) to {}:{}...\r\n",
            profile.protocol.label(),
            profile.host,
            profile.port
        );
        tab.terminal.write_local_message(&msg);

        let req = ConnectRequest {
            tab_id,
            profile,
            password,
            cols: cols as u16,
            rows: rows as u16,
        };
        let tx = self.net.connect(req, self.hwnd);
        tab.cmd_tx = Some(tx);
        self.invalidate();
    }

    fn close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        let mut tab = self.tabs.remove(idx);
        tab.disconnect();
        tab.logger.stop();
        if self.active_tab >= self.tabs.len() && !self.tabs.is_empty() {
            self.active_tab = self.tabs.len() - 1;
        }
        self.update_window_title();
        self.invalidate();
    }

    fn resize_all_tabs(&mut self) {
        let (cols, rows) = self.grid_dims();
        for tab in &mut self.tabs {
            tab.terminal.resize(cols, rows);
            tab.clamp_scroll();
            tab.send_resize(cols as u16, rows as u16);
        }
    }

    fn process_network_events(&mut self) {
        let events = self.net.drain_events();
        if events.is_empty() {
            return;
        }
        let mut title_changed = false;
        let mut chrome_changed = false;
        for (tab_id, ev) in events {
            let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) else {
                continue;
            };
            match ev {
                ConnEvent::Connected(msg) => {
                    tab.status = ConnStatus::Connected;
                    tab.status_text = msg;
                    tab.terminal.reset();
                    chrome_changed = true;
                }
                ConnEvent::Data(bytes) => {
                    tab.logger.write_bytes(&bytes);
                    let was_at_bottom = tab.scroll_offset == 0;
                    let old_sb = tab.terminal.state().scrollback_len();
                    let replies = tab.terminal.feed(&bytes);
                    for reply in replies {
                        tab.send_bytes(reply);
                    }
                    if !was_at_bottom {
                        let added = tab.terminal.state().scrollback_len().saturating_sub(old_sb);
                        tab.scroll_offset = (tab.scroll_offset + added)
                            .min(tab.terminal.state().scrollback_len());
                    }
                    if tab.terminal.state().title_dirty {
                        tab.terminal.state_mut().title_dirty = false;
                        title_changed = true;
                        chrome_changed = true;
                    }
                }
                ConnEvent::Disconnected(msg) => {
                    tab.status = ConnStatus::Disconnected;
                    tab.status_text = msg.clone();
                    tab.cmd_tx = None;
                    let note = format!("\r\n\x1b[33m[Disconnected]\x1b[0m {}\r\n", msg);
                    tab.terminal.write_local_message(&note);
                    chrome_changed = true;
                }
                ConnEvent::Error(err) => {
                    tab.status = ConnStatus::Error;
                    tab.status_text = err.clone();
                    tab.cmd_tx = None;
                    let note = format!("\r\n\x1b[31m[Error]\x1b[0m {}\r\n", err);
                    tab.terminal.write_local_message(&note);
                    chrome_changed = true;
                }
            }
        }
        if title_changed {
            self.update_window_title();
        }
        self.schedule_net_repaint(chrome_changed);
    }

    fn copy_selection(&mut self) -> bool {
        let text = if let Some(tab) = self.current_tab() {
            if let Some(sel) = tab.selection {
                tab.terminal.state().extract_text(sel.anchor, sel.end)
            } else {
                return false;
            }
        } else {
            return false;
        };
        if !text.is_empty() {
            set_clipboard_text(self.hwnd, &text);
            let suffix = self.tr().status_copied_fmt_suffix;
            if let Some(tab) = self.current_tab_mut() {
                tab.status_text = format!("{}{}", text.chars().count(), suffix);
            }
            self.invalidate();
            true
        } else {
            false
        }
    }

    fn paste_clipboard(&mut self) {
        let Some(text) = get_clipboard_text(self.hwnd) else {
            return;
        };
        if text.is_empty() {
            return;
        }
        let normalized = text.replace("\r\n", "\r").replace('\n', "\r");
        let Some(tab) = self.current_tab_mut() else {
            return;
        };
        tab.scroll_offset = 0;
        let bracketed = tab.terminal.state().bracketed_paste;
        let payload = if bracketed {
            let mut v = Vec::with_capacity(normalized.len() + 12);
            v.extend_from_slice(b"\x1b[200~");
            v.extend_from_slice(normalized.as_bytes());
            v.extend_from_slice(b"\x1b[201~");
            v
        } else {
            normalized.into_bytes()
        };
        tab.send_bytes(payload);
        self.invalidate();
    }

    fn toggle_active_logging(&mut self) {
        let tr = self.tr();
        let Some(tab) = self.current_tab_mut() else {
            return;
        };
        match tab.toggle_logging(tr.err_log_create) {
            Ok(Some(path)) => {
                tab.status_text = format!("{}: {}", tr.status_log_started, path.display());
            }
            Ok(None) => {
                tab.status_text = tr.status_log_stopped.to_string();
            }
            Err(e) => {
                tab.status_text = e;
            }
        }
        self.invalidate();
    }

    fn clear_active_terminal(&mut self) {
        if let Some(tab) = self.current_tab_mut() {
            tab.terminal.clear_scrollback();
            tab.terminal.feed(b"\x1b[2J\x1b[H");
            tab.scroll_offset = 0;
            tab.selection = None;
        }
        self.invalidate();
    }

    fn adjust_font_size(&mut self, delta: i32) {
        let next = (self.config.font_size + delta).clamp(7, 36);
        if next != self.config.font_size {
            self.config.font_size = next;
            let _ = self.config.save();
            self.rebuild_fonts();
            self.invalidate();
        }
    }

    fn open_font_dialog(&mut self) {
        if let Some(res) = show_font_dialog(
            self.hwnd,
            self.lang,
            &self.config.font_name,
            self.config.font_size,
        ) {
            self.config.font_name = res.font_name;
            self.config.font_size = res.font_size;
            let _ = self.config.save();
            self.rebuild_fonts();
        }
        self.invalidate();
    }

    fn pixel_to_cell(&self, x: i32, y: i32) -> Option<Pos> {
        let tr = self.term_rect();
        if y < tr.top || y >= tr.bottom {
            return None;
        }
        let tab = self.current_tab()?;
        let st = tab.terminal.state();
        let rel_x = (x - tr.left - self.pad_x()).max(0);
        let rel_y = (y - tr.top - self.pad_y()).max(0);
        let col = ((rel_x / self.cell_w) as usize).min(st.cols.saturating_sub(1));
        let vis_row = ((rel_y / self.cell_h) as usize).min(st.rows.saturating_sub(1));
        let top_abs = st.scrollback_len().saturating_sub(tab.scroll_offset);
        let abs_row = (top_abs + vis_row).min(st.total_lines().saturating_sub(1));
        Some(Pos { row: abs_row, col })
    }

    fn update_ime_position(&self) {
        let Some(tab) = self.current_tab() else {
            return;
        };
        let tr = self.term_rect();
        let st = tab.terminal.state();
        let x = tr.left + self.pad_x() + (st.cursor_col as i32) * self.cell_w;
        let y = tr.top + self.pad_y() + (st.cursor_row as i32) * self.cell_h;
        unsafe {
            let himc = ImmGetContext(self.hwnd);
            if !himc.is_null() {
                let cf = COMPOSITIONFORM {
                    dwStyle: CFS_POINT,
                    ptCurrentPos: POINT { x, y },
                    rcArea: empty_rect(),
                };
                ImmSetCompositionWindow(himc, &cf);
                ImmReleaseContext(self.hwnd, himc);
            }
        }
    }

    fn build_lang_menu(&self) -> windows_sys::Win32::UI::WindowsAndMessaging::HMENU {
        unsafe {
            let m = CreatePopupMenu();
            let cur = self.config.language.trim().to_ascii_lowercase();
            let items: &[(u32, &str, &str)] = &[
                (CMD_LANG_AUTO, self.tr().lang_auto, "auto"),
                (CMD_LANG_KO, "한국어 (Korean)", "ko"),
                (CMD_LANG_EN, "English", "en"),
                (CMD_LANG_JA, "日本語 (Japanese)", "ja"),
                (CMD_LANG_ZH, "中文 (简体)", "zh"),
            ];
            for &(id, label, code) in items {
                let w = to_wide(label);
                let flags = MF_STRING | if cur == code || (code == "auto" && cur.is_empty()) { MF_CHECKED } else { 0 };
                AppendMenuW(m, flags, id as usize, w.as_ptr());
            }
            m
        }
    }

    fn handle_lang_cmd(&mut self, cmd: u32) -> bool {
        match cmd {
            CMD_LANG_AUTO => self.set_language_pref("auto"),
            CMD_LANG_KO => self.set_language_pref("ko"),
            CMD_LANG_EN => self.set_language_pref("en"),
            CMD_LANG_JA => self.set_language_pref("ja"),
            CMD_LANG_ZH => self.set_language_pref("zh"),
            _ => return false,
        }
        true
    }

    fn show_language_menu(&mut self) {
        unsafe {
            let menu = self.build_lang_menu();
            if menu.is_null() {
                return;
            }
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                null(),
            ) as u32;
            DestroyMenu(menu);
            self.handle_lang_cmd(cmd);
        }
    }

    fn show_context_menu(&mut self) {
        let tr = self.tr();
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let add = |id: u32, label: &str| {
                let w = to_wide(label);
                AppendMenuW(menu, MF_STRING, id as usize, w.as_ptr());
            };
            add(CMD_COPY, tr.ctx_copy);
            add(CMD_PASTE, tr.ctx_paste);
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            let log_label = if self.current_tab().map(|t| t.logger.is_active()).unwrap_or(false) {
                tr.ctx_log_stop
            } else {
                tr.ctx_log_start
            };
            add(CMD_LOG_TOGGLE, log_label);
            add(CMD_CLEAR, tr.ctx_clear);
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            add(CMD_RECONNECT, tr.ctx_reconnect);
            add(CMD_NEW_CONN, tr.ctx_new_conn);
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            add(CMD_FONT_SETTINGS, tr.ctx_font);
            let lang_menu = self.build_lang_menu();
            let lang_label = to_wide(tr.ctx_language);
            AppendMenuW(menu, MF_POPUP, lang_menu as usize, lang_label.as_ptr());

            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                null(),
            ) as u32;
            DestroyMenu(menu);

            if self.handle_lang_cmd(cmd) {
                return;
            }
            match cmd {
                CMD_COPY => {
                    self.copy_selection();
                }
                CMD_PASTE => self.paste_clipboard(),
                CMD_LOG_TOGGLE => self.toggle_active_logging(),
                CMD_CLEAR => self.clear_active_terminal(),
                CMD_RECONNECT => self.reconnect_active_tab(),
                CMD_NEW_CONN => self.open_connect_dialog(),
                CMD_FONT_SETTINGS => self.open_font_dialog(),
                _ => {}
            }
        }
    }

    fn paint(&mut self) {
        let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
        let hdc = unsafe { BeginPaint(self.hwnd, &mut ps) };
        if hdc.is_null() {
            return;
        }

        self.ensure_backbuffer(hdc);
        let dc = self.mem_dc;

        let active_id = self.current_tab().map(|t| t.id).unwrap_or(0);
        let active_scroll = self.current_tab().map(|t| t.scroll_offset).unwrap_or(0);
        if active_id != self.prev_tab_id || active_scroll != self.prev_scroll_offset {
            self.chrome_dirty = true;
            self.term_full_dirty = true;
            self.prev_tab_id = active_id;
            self.prev_scroll_offset = active_scroll;
        }

        if self.chrome_dirty {
            self.draw_top_bar(dc);
            self.draw_status_bar(dc);
            self.chrome_dirty = false;
        }
        self.draw_terminal_area(dc);
        self.draw_scrollbar(dc);
        self.last_paint = Instant::now();

        let pr = ps.rcPaint;
        let pw = (pr.right - pr.left).max(0);
        let ph = (pr.bottom - pr.top).max(0);
        unsafe {
            if pw > 0 && ph > 0 {
                BitBlt(hdc, pr.left, pr.top, pw, ph, dc, pr.left, pr.top, SRCCOPY);
            } else {
                BitBlt(hdc, 0, 0, self.client_w, self.client_h, dc, 0, 0, SRCCOPY);
            }
            EndPaint(self.hwnd, &ps);
        }
    }

    fn draw_top_bar(&mut self, dc: HDC) {
        let h = self.top_bar_h();
        let bar_rc = RECT {
            left: 0,
            top: 0,
            right: self.client_w,
            bottom: h,
        };
        fill_solid(dc, &bar_rc, theme::BAR_BG);

        // Right-aligned quick action buttons
        let tr = self.tr();
        let is_logging = self
            .current_tab()
            .map(|t| t.logger.is_active())
            .unwrap_or(false);
        let btn_specs: &[(TopAction, &str, i32)] = &[
            (TopAction::Language, self.lang.badge(), 34),
            (TopAction::Font, tr.btn_font, 52),
            (TopAction::Paste, tr.btn_paste, 58),
            (TopAction::Copy, tr.btn_copy, 48),
            (
                TopAction::ToggleLog,
                if is_logging { "● REC" } else { tr.btn_log },
                54,
            ),
            (TopAction::Reconnect, tr.btn_reconnect, 72),
            (TopAction::Sessions, tr.btn_sessions, 66),
        ];

        self.action_btns.clear();
        let mut right_x = self.client_w - self.s(8);
        let btn_h = self.s(24);
        let btn_top = (h - btn_h) / 2;
        let gap = self.s(4);

        unsafe {
            SelectObject(dc, self.font_ui as _);
            SetBkMode(dc, TRANSPARENT as i32);
        }

        for &(action, label, w_px) in btn_specs {
            let bw = self.s(w_px);
            let rect = RECT {
                left: right_x - bw,
                top: btn_top,
                right: right_x,
                bottom: btn_top + btn_h,
            };
            let bg = if action == TopAction::ToggleLog && is_logging {
                theme::BTN_REC_BG
            } else if self.hover_btn == Some(action) {
                theme::BTN_HOVER_BG
            } else {
                theme::BTN_BG
            };
            fill_solid(dc, &rect, bg);
            draw_text_single(dc, label, &rect, theme::BTN_TEXT, DT_CENTER | DT_VCENTER);
            self.action_btns.push(ActionBtn { action, rect });
            right_x -= bw + gap;
        }

        // Tabs on the left
        let plus_w = self.s(30);
        let tabs_max_right = (right_x - plus_w - self.s(10)).max(self.s(60));
        let count = self.tabs.len();
        self.tab_hits.clear();

        let mut x = self.s(6);
        let tab_top = self.s(4);
        let tab_bottom = h;
        let tab_w = if count == 0 {
            0
        } else {
            ((tabs_max_right - x) / count as i32).clamp(self.s(96), self.s(200))
        };

        for i in 0..count {
            let is_active = i == self.active_tab;
            let tab_rect = RECT {
                left: x,
                top: tab_top,
                right: (x + tab_w - self.s(2)).min(tabs_max_right),
                bottom: tab_bottom,
            };
            let bg = if is_active {
                theme::TAB_ACTIVE_BG
            } else if self.hover_tab == Some(i) {
                theme::TAB_HOVER_BG
            } else {
                theme::TAB_INACTIVE_BG
            };
            fill_solid(dc, &tab_rect, bg);

            if is_active {
                let accent = RECT {
                    left: tab_rect.left,
                    top: tab_rect.top,
                    right: tab_rect.right,
                    bottom: tab_rect.top + self.s(2),
                };
                fill_solid(dc, &accent, theme::TAB_ACTIVE_ACCENT);
            }

            // Status dot
            let dot_color = match self.tabs[i].status {
                ConnStatus::Connected => theme::DOT_CONNECTED,
                ConnStatus::Connecting => theme::DOT_CONNECTING,
                ConnStatus::Error => theme::DOT_ERROR,
                ConnStatus::Disconnected => theme::DOT_DISCONNECTED,
            };
            let dot_d = self.s(7);
            let dot_x = tab_rect.left + self.s(9);
            let dot_y = (tab_rect.top + tab_rect.bottom - dot_d) / 2;
            draw_dot(dc, dot_x, dot_y, dot_d, dot_color);

            // Close button rect
            let close_sz = self.s(18);
            let close_rect = RECT {
                left: tab_rect.right - close_sz - self.s(5),
                top: (tab_rect.top + tab_rect.bottom - close_sz) / 2,
                right: tab_rect.right - self.s(5),
                bottom: (tab_rect.top + tab_rect.bottom + close_sz) / 2,
            };

            if self.hover_close == Some(i) {
                fill_solid(dc, &close_rect, theme::BTN_HOVER_BG);
            }
            draw_text_single(
                dc,
                "×",
                &close_rect,
                if is_active {
                    theme::TAB_TEXT_ACTIVE
                } else {
                    theme::TAB_TEXT_INACTIVE
                },
                DT_CENTER | DT_VCENTER,
            );

            // Title text
            let title_rect = RECT {
                left: dot_x + dot_d + self.s(6),
                top: tab_rect.top,
                right: close_rect.left - self.s(4),
                bottom: tab_rect.bottom,
            };
            unsafe {
                SelectObject(
                    dc,
                    if is_active {
                        self.font_ui_bold
                    } else {
                        self.font_ui
                    } as _,
                );
            }
            let mut label = self.tabs[i].title();
            if self.tabs[i].logger.is_active() {
                label = format!("● {}", label);
            }
            draw_text_single(
                dc,
                &label,
                &title_rect,
                if is_active {
                    theme::TAB_TEXT_ACTIVE
                } else {
                    theme::TAB_TEXT_INACTIVE
                },
                DT_LEFT | DT_VCENTER | DT_END_ELLIPSIS,
            );

            self.tab_hits.push(TabHit {
                tab_rect,
                close_rect,
            });
            x += tab_w;
        }

        // [+] New Tab button
        let plus_rect = RECT {
            left: x + self.s(4),
            top: btn_top,
            right: x + self.s(4) + plus_w,
            bottom: btn_top + btn_h,
        };
        fill_solid(
            dc,
            &plus_rect,
            if self.hover_plus {
                theme::BTN_HOVER_BG
            } else {
                theme::BTN_BG
            },
        );
        unsafe { SelectObject(dc, self.font_ui_bold as _) };
        draw_text_single(dc, "+", &plus_rect, theme::TAB_TEXT_ACTIVE, DT_CENTER | DT_VCENTER);
        self.plus_rect = plus_rect;

        // Bottom hairline border
        let border = RECT {
            left: 0,
            top: h - 1,
            right: self.client_w,
            bottom: h,
        };
        fill_solid(dc, &border, theme::BAR_BORDER);
    }

    fn draw_terminal_area(&mut self, dc: HDC) {
        let tr = self.term_rect();
        let active_idx = self.active_tab;
        if active_idx >= self.tabs.len() {
            fill_solid(dc, &tr, theme::TERM_BG);
            self.draw_welcome(dc, &tr);
            self.term_full_dirty = false;
            self.prev_cursor = None;
            return;
        }

        let origin_x = tr.left + self.pad_x();
        let origin_y = tr.top + self.pad_y();
        let cell_w = self.cell_w;
        let cell_h = self.cell_h;
        let font_regular = self.font_regular;
        let font_bold = self.font_bold;
        let font_italic = self.font_italic;
        let focused = self.focused;
        let blink_on = self.cursor_blink_on;

        let tab = &mut self.tabs[active_idx];
        let st = tab.terminal.state();
        let rows = st.rows;
        let cols = st.cols;
        let top_abs = st.scrollback_len().saturating_sub(tab.scroll_offset);
        let show_cursor =
            tab.scroll_offset == 0 && st.cursor_visible && (!focused || blink_on);
        let cur_pos = (st.cursor_row, st.cursor_col);
        let full = self.term_full_dirty || st.full_redraw || tab.selection.is_some();

        if full {
            fill_solid(dc, &tr, theme::TERM_BG);
        }

        let old_cur_row = self.prev_cursor.map(|(r, _)| r);
        let selection = tab.selection;

        // Cached GDI state avoids redundant kernel transitions across runs
        let mut last_font: HFONT = null_mut();
        let mut last_fg: COLORREF = u32::MAX;
        let mut last_bg: COLORREF = u32::MAX;
        let dc_pen = unsafe { GetStockObject(DC_PEN as i32) };

        for vis_row in 0..rows {
            let row_dirty = full
                || st.dirty_rows.get(vis_row).copied().unwrap_or(true)
                || old_cur_row == Some(vis_row)
                || vis_row == cur_pos.0;
            if !row_dirty {
                continue;
            }

            let abs_row = top_abs + vis_row;
            let Some(line) = st.line_at(abs_row) else {
                continue;
            };
            let y = origin_y + (vis_row as i32) * cell_h;

            // Clear trailing margin right of grid on incremental redraws
            if !full {
                let row_right = origin_x + (cols as i32) * cell_w;
                if row_right < tr.right {
                    fill_solid(
                        dc,
                        &RECT {
                            left: row_right,
                            top: y,
                            right: tr.right,
                            bottom: y + cell_h,
                        },
                        theme::TERM_BG,
                    );
                }
            }

            let mut col = 0usize;
            while col < cols && col < line.cells.len() {
                let cell = line.cells[col];
                if (cell.flags & FLAG_WIDE_CONT) != 0 {
                    col += 1;
                    continue;
                }

                let is_sel = selection.map(|s| s.contains(abs_row, col)).unwrap_or(false);
                let is_cur = show_cursor && vis_row == cur_pos.0 && col == cur_pos.1;
                let style = cell_style(&cell, is_sel, is_cur && focused);
                let (fg, bg, bold, italic, underline, strike) = style;

                // Batch consecutive cells with identical style using reusable scratch buffers
                let start_col = col;
                self.run_utf16.clear();
                self.run_dx.clear();
                let mut span_cols = 0usize;

                while col < cols && col < line.cells.len() {
                    let c = line.cells[col];
                    if (c.flags & FLAG_WIDE_CONT) != 0 {
                        col += 1;
                        continue;
                    }
                    let c_sel = selection.map(|s| s.contains(abs_row, col)).unwrap_or(false);
                    let c_cur = show_cursor && vis_row == cur_pos.0 && col == cur_pos.1;
                    if cell_style(&c, c_sel, c_cur && focused) != style {
                        break;
                    }
                    let ch = if (c.flags & FLAG_HIDDEN) != 0 { ' ' } else { c.ch };
                    let w_cells = (c.width as usize).max(1);
                    let adv = (w_cells as i32) * cell_w;
                    let code = ch as u32;
                    if code < 0x10000 {
                        self.run_utf16.push(code as u16);
                        self.run_dx.push(adv);
                    } else {
                        let mut tmp = [0u16; 2];
                        let encoded = ch.encode_utf16(&mut tmp);
                        self.run_utf16.push(encoded[0]);
                        self.run_utf16.push(encoded[1]);
                        self.run_dx.push(adv);
                        self.run_dx.push(0);
                    }
                    span_cols += w_cells;
                    col += w_cells;
                }

                let x = origin_x + (start_col as i32) * cell_w;
                let rect = RECT {
                    left: x,
                    top: y,
                    right: x + (span_cols as i32) * cell_w,
                    bottom: y + cell_h,
                };

                unsafe {
                    let font = if bold {
                        font_bold
                    } else if italic {
                        font_italic
                    } else {
                        font_regular
                    };
                    if font != last_font {
                        SelectObject(dc, font as _);
                        last_font = font;
                    }
                    if fg != last_fg {
                        SetTextColor(dc, fg);
                        last_fg = fg;
                    }
                    if bg != last_bg {
                        SetBkColor(dc, bg);
                        last_bg = bg;
                    }
                    ExtTextOutW(
                        dc,
                        x,
                        y,
                        ETO_OPAQUE | ETO_CLIPPED,
                        &rect,
                        self.run_utf16.as_ptr(),
                        self.run_utf16.len() as u32,
                        self.run_dx.as_ptr(),
                    );

                    if underline || strike {
                        let old_pen = SelectObject(dc, dc_pen);
                        SetDCPenColor(dc, fg);
                        if underline {
                            let uy = rect.bottom - 2;
                            MoveToEx(dc, rect.left, uy, null_mut());
                            LineTo(dc, rect.right, uy);
                        }
                        if strike {
                            let sy = (rect.top + rect.bottom) / 2;
                            MoveToEx(dc, rect.left, sy, null_mut());
                            LineTo(dc, rect.right, sy);
                        }
                        SelectObject(dc, old_pen);
                    }
                }
            }
        }

        // Unfocused hollow cursor box
        if show_cursor && !focused {
            let cx = origin_x + (cur_pos.1 as i32) * cell_w;
            let cy = origin_y + (cur_pos.0 as i32) * cell_h;
            draw_rect_outline(
                dc,
                &RECT {
                    left: cx,
                    top: cy,
                    right: cx + cell_w,
                    bottom: cy + cell_h,
                },
                theme::CURSOR_BG,
            );
        }

        tab.terminal.state_mut().clear_dirty();
        self.term_full_dirty = false;
        self.prev_cursor = Some(cur_pos);
    }

    fn draw_welcome(&self, dc: HDC, tr: &RECT) {
        let s = self.tr();
        let lines = [
            (s.welcome_title, true, theme::TAB_ACTIVE_ACCENT),
            ("", false, theme::STATUS_TEXT),
            (s.welcome_line1, false, theme::TERM_FG),
            (s.welcome_line2, false, theme::STATUS_TEXT),
            (s.welcome_line3, false, theme::STATUS_TEXT),
            (s.welcome_line4, false, theme::STATUS_TEXT),
            (s.welcome_line5, false, theme::STATUS_TEXT),
        ];
        let line_h = self.s(26);
        let total_h = line_h * lines.len() as i32;
        let start_y = tr.top + ((tr.bottom - tr.top) - total_h) / 2;
        unsafe { SetBkMode(dc, TRANSPARENT as i32) };
        for (i, &(text, bold, color)) in lines.iter().enumerate() {
            unsafe {
                SelectObject(
                    dc,
                    if bold {
                        self.font_ui_bold
                    } else {
                        self.font_ui
                    } as _,
                );
            }
            let r = RECT {
                left: tr.left,
                top: start_y + (i as i32) * line_h,
                right: tr.right,
                bottom: start_y + ((i as i32) + 1) * line_h,
            };
            draw_text_single(dc, text, &r, color, DT_CENTER | DT_VCENTER);
        }
    }

    fn draw_scrollbar(&mut self, dc: HDC) {
        let top = self.top_bar_h();
        let bottom = (self.client_h - self.status_bar_h()).max(top + 1);
        let rect = RECT {
            left: (self.client_w - self.scrollbar_w()).max(0),
            top,
            right: self.client_w,
            bottom,
        };
        self.scrollbar_rect = rect;
        fill_solid(dc, &rect, theme::SCROLL_TRACK);

        let Some(tab) = self.current_tab() else {
            return;
        };
        let st = tab.terminal.state();
        let sb_len = st.scrollback_len();
        if sb_len == 0 {
            return;
        }
        let track_h = (rect.bottom - rect.top).max(1);
        let total = sb_len + st.rows;
        let thumb_h = ((st.rows as i64 * track_h as i64) / total as i64)
            .max(self.s(24) as i64)
            .min(track_h as i64) as i32;
        let max_y = (track_h - thumb_h).max(1);
        let frac_from_top = (sb_len - tab.scroll_offset) as f64 / sb_len as f64;
        let thumb_top = rect.top + (frac_from_top * max_y as f64) as i32;
        let thumb_rect = RECT {
            left: rect.left + 2,
            top: thumb_top,
            right: rect.right - 2,
            bottom: thumb_top + thumb_h,
        };
        fill_solid(dc, &thumb_rect, theme::SCROLL_THUMB);
    }

    fn draw_status_bar(&self, dc: HDC) {
        let h = self.status_bar_h();
        let top = (self.client_h - h).max(0);
        let bar = RECT {
            left: 0,
            top,
            right: self.client_w,
            bottom: self.client_h,
        };
        fill_solid(dc, &bar, theme::STATUS_BG);
        fill_solid(
            dc,
            &RECT {
                left: 0,
                top,
                right: self.client_w,
                bottom: top + 1,
            },
            theme::BAR_BORDER,
        );

        unsafe {
            SelectObject(dc, self.font_ui as _);
            SetBkMode(dc, TRANSPARENT as i32);
        }

        let (left_text, right_text) = if let Some(tab) = self.current_tab() {
            let st = tab.terminal.state();
            let mut left = format!(
                "{} | {}:{} — {}",
                tab.profile.protocol.label(),
                tab.profile.host,
                tab.profile.port,
                tab.status_text
            );
            if let Some(p) = tab.logger.current_path() {
                left.push_str(&format!(
                    "  [LOG: {} ({} B)]",
                    p.file_name().and_then(|f| f.to_str()).unwrap_or("log"),
                    tab.logger.bytes_written()
                ));
            }
            let scroll_str = if tab.scroll_offset > 0 {
                format!("Scroll -{} | ", tab.scroll_offset)
            } else {
                String::new()
            };
            let ka_str = match tab.profile.effective_keepalive_secs() {
                Some(s) => format!("KA {}s | ", s),
                None => "KA OFF | ".to_string(),
            };
            let right = format!(
                "{}{}{}×{} | {} {}pt | UTF-8",
                scroll_str, ka_str, st.cols, st.rows, self.config.font_name, self.config.font_size
            );
            (left, right)
        } else {
            let (cols, rows) = self.grid_dims();
            (
                self.tr().status_ready.to_string(),
                format!(
                    "{}×{} | {} {}pt | UTF-8",
                    cols, rows, self.config.font_name, self.config.font_size
                ),
            )
        };

        let left_rc = RECT {
            left: self.s(10),
            top,
            right: self.client_w - self.s(370),
            bottom: self.client_h,
        };
        let right_rc = RECT {
            left: self.client_w - self.s(365),
            top,
            right: self.client_w - self.s(10),
            bottom: self.client_h,
        };
        draw_text_single(dc, &left_text, &left_rc, theme::STATUS_TEXT, DT_LEFT | DT_VCENTER | DT_END_ELLIPSIS);
        draw_text_single(dc, &right_text, &right_rc, theme::STATUS_TEXT, DT_RIGHT | DT_VCENTER);
    }

    fn handle_key_down(&mut self, vk: u16, is_sys: bool) -> bool {
        let ctrl = is_key_down(VK_CONTROL);
        let shift = is_key_down(VK_SHIFT);
        let alt = is_sys || is_key_down(VK_MENU);

        // Application shortcuts
        if ctrl && !alt {
            match vk {
                0x4E | 0x54 if !shift => {
                    // Ctrl+N / Ctrl+T
                    self.open_connect_dialog();
                    return true;
                }
                0x57 if !shift => {
                    // Ctrl+W
                    if !self.tabs.is_empty() {
                        self.close_tab(self.active_tab);
                    }
                    return true;
                }
                VK_TAB => {
                    if self.tabs.len() > 1 {
                        if shift {
                            self.active_tab = (self.active_tab + self.tabs.len() - 1) % self.tabs.len();
                        } else {
                            self.active_tab = (self.active_tab + 1) % self.tabs.len();
                        }
                        self.update_window_title();
                        self.invalidate();
                    }
                    return true;
                }
                0x31..=0x39 if !shift => {
                    let idx = (vk - 0x31) as usize;
                    if idx < self.tabs.len() {
                        self.active_tab = idx;
                        self.update_window_title();
                        self.invalidate();
                    }
                    return true;
                }
                0x43 if shift => {
                    // Ctrl+Shift+C
                    self.copy_selection();
                    return true;
                }
                0x56 if shift => {
                    // Ctrl+Shift+V
                    self.paste_clipboard();
                    return true;
                }
                0x4C if shift => {
                    // Ctrl+Shift+L
                    self.toggle_active_logging();
                    return true;
                }
                0x4B if shift => {
                    // Ctrl+Shift+K
                    self.clear_active_terminal();
                    return true;
                }
                0x52 if shift => {
                    // Ctrl+Shift+R
                    self.reconnect_active_tab();
                    return true;
                }
                VK_INSERT if !shift => {
                    self.copy_selection();
                    return true;
                }
                0xBB | 0x6B => {
                    // Ctrl + '=' / Numpad '+'
                    self.adjust_font_size(1);
                    return true;
                }
                0xBD | 0x6D => {
                    // Ctrl + '-' / Numpad '-'
                    self.adjust_font_size(-1);
                    return true;
                }
                0x30 if !shift => {
                    // Ctrl+0 reset font size
                    self.config.font_size = 11;
                    let _ = self.config.save();
                    self.rebuild_fonts();
                    self.invalidate();
                    return true;
                }
                0x43 if !shift => {
                    // Smart Ctrl+C: copy if selection exists, otherwise send SIGINT (0x03)
                    if self.current_tab().and_then(|t| t.selection).is_some() {
                        self.copy_selection();
                        if let Some(t) = self.current_tab_mut() {
                            t.selection = None;
                        }
                        self.invalidate();
                        return true;
                    }
                }
                _ => {}
            }
        }

        if shift && !ctrl && !alt {
            match vk {
                VK_INSERT => {
                    self.paste_clipboard();
                    return true;
                }
                VK_PRIOR => {
                    if let Some(tab) = self.current_tab_mut() {
                        let page = tab.terminal.state().rows.saturating_sub(2).max(1);
                        tab.scroll_offset = (tab.scroll_offset + page)
                            .min(tab.terminal.state().scrollback_len());
                        self.invalidate();
                    }
                    return true;
                }
                VK_NEXT => {
                    if let Some(tab) = self.current_tab_mut() {
                        let page = tab.terminal.state().rows.saturating_sub(2).max(1);
                        tab.scroll_offset = tab.scroll_offset.saturating_sub(page);
                        self.invalidate();
                    }
                    return true;
                }
                _ => {}
            }
        }

        let Some(tab) = self.current_tab() else {
            return false;
        };
        let app_cursor = tab.terminal.state().app_cursor_keys;

        if let Some(bytes) = encode_special_key(vk, ctrl, shift, alt, app_cursor) {
            if let Some(t) = self.current_tab_mut() {
                t.scroll_offset = 0;
                t.selection = None;
                t.send_bytes(bytes);
            }
            self.cursor_blink_on = true;
            self.invalidate();
            return true;
        }

        // Ctrl+A..Z handled in WM_CHAR, except Ctrl+Space (NUL)
        if ctrl && !alt && vk == 0x20 {
            if let Some(t) = self.current_tab_mut() {
                t.scroll_offset = 0;
                t.send_bytes(vec![0x00]);
            }
            return true;
        }

        false
    }

    fn handle_char(&mut self, code_unit: u16) {
        let ch = if (0xD800..=0xDBFF).contains(&code_unit) {
            self.pending_surrogate = Some(code_unit);
            return;
        } else if (0xDC00..=0xDFFF).contains(&code_unit) {
            if let Some(hi) = self.pending_surrogate.take() {
                let cp = 0x10000 + (((hi as u32 - 0xD800) << 10) | (code_unit as u32 - 0xDC00));
                match char::from_u32(cp) {
                    Some(c) => c,
                    None => return,
                }
            } else {
                return;
            }
        } else {
            self.pending_surrogate = None;
            match char::from_u32(code_unit as u32) {
                Some(c) => c,
                None => return,
            }
        };

        // Backspace/Enter/Tab/Esc already handled cleanly in WM_KEYDOWN
        if matches!(ch, '\x08' | '\x7f' | '\r' | '\t' | '\x1b') {
            return;
        }

        let alt = is_key_down(VK_MENU) && !is_key_down(VK_CONTROL);
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        let mut bytes = Vec::with_capacity(s.len() + 1);
        if alt {
            bytes.push(0x1B);
        }
        bytes.extend_from_slice(s.as_bytes());

        if let Some(tab) = self.current_tab_mut() {
            tab.scroll_offset = 0;
            tab.selection = None;
            tab.send_bytes(bytes);
            self.cursor_blink_on = true;
            self.invalidate();
        }
    }

    fn handle_mouse_down(&mut self, x: i32, y: i32) {
        // 1. Check top bar hits
        if y < self.top_bar_h() {
            if pt_in_rect(&self.plus_rect, x, y) {
                self.open_connect_dialog();
                return;
            }
            for btn in self.action_btns.clone() {
                if pt_in_rect(&btn.rect, x, y) {
                    match btn.action {
                        TopAction::Language => self.show_language_menu(),
                        TopAction::Font => self.open_font_dialog(),
                        TopAction::Sessions => self.open_connect_dialog(),
                        TopAction::Reconnect => self.reconnect_active_tab(),
                        TopAction::ToggleLog => self.toggle_active_logging(),
                        TopAction::Copy => {
                            self.copy_selection();
                        }
                        TopAction::Paste => self.paste_clipboard(),
                    }
                    return;
                }
            }
            for (i, hit) in self.tab_hits.clone().iter().enumerate() {
                if pt_in_rect(&hit.close_rect, x, y) {
                    self.close_tab(i);
                    return;
                }
                if pt_in_rect(&hit.tab_rect, x, y) {
                    self.active_tab = i;
                    self.update_window_title();
                    self.invalidate();
                    return;
                }
            }
            return;
        }

        // 2. Check scrollbar
        if pt_in_rect(&self.scrollbar_rect, x, y) {
            self.dragging_scrollbar = true;
            unsafe { SetCapture(self.hwnd) };
            self.scroll_to_mouse_y(y);
            return;
        }

        // 3. Terminal text selection
        if let Some(pos) = self.pixel_to_cell(x, y) {
            if let Some(tab) = self.current_tab_mut() {
                tab.selection = Some(Selection {
                    anchor: pos,
                    end: pos,
                });
            }
            self.selecting = true;
            unsafe { SetCapture(self.hwnd) };
            self.invalidate();
        }
    }

    fn handle_double_click(&mut self, x: i32, y: i32) {
        if y < self.top_bar_h() {
            return;
        }
        let Some(pos) = self.pixel_to_cell(x, y) else {
            return;
        };
        let Some(tab) = self.current_tab_mut() else {
            return;
        };
        let st = tab.terminal.state();
        let Some(line) = st.line_at(pos.row) else {
            return;
        };
        if pos.col >= line.cells.len() {
            return;
        }
        let is_word = |c: char| !c.is_whitespace() && !matches!(c, '(' | ')' | '[' | ']' | '{' | '}' | '"' | '\'' | ',' | ';' | '<' | '>');
        let mut c0 = pos.col;
        while c0 > 0 && is_word(line.cells[c0 - 1].ch) {
            c0 -= 1;
        }
        let mut c1 = pos.col;
        while c1 + 1 < line.cells.len() && is_word(line.cells[c1 + 1].ch) {
            c1 += 1;
        }
        tab.selection = Some(Selection {
            anchor: Pos { row: pos.row, col: c0 },
            end: Pos { row: pos.row, col: c1 },
        });
        if self.config.copy_on_select {
            self.copy_selection();
        }
        self.invalidate();
    }

    fn handle_mouse_move(&mut self, x: i32, y: i32) {
        if self.dragging_scrollbar {
            self.scroll_to_mouse_y(y);
            return;
        }
        if self.selecting {
            if let Some(pos) = self.pixel_to_cell(x, y) {
                if let Some(tab) = self.current_tab_mut() {
                    if let Some(sel) = tab.selection.as_mut() {
                        sel.end = pos;
                    }
                }
                self.invalidate();
            }
            return;
        }

        // Update hover states on top bar
        let old_state = (self.hover_tab, self.hover_close, self.hover_plus, self.hover_btn);
        self.hover_tab = None;
        self.hover_close = None;
        self.hover_plus = false;
        self.hover_btn = None;

        if y < self.top_bar_h() {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::SetCursor(LoadCursorW(
                    null_mut(),
                    IDC_ARROW,
                ));
            }
            if pt_in_rect(&self.plus_rect, x, y) {
                self.hover_plus = true;
            }
            for btn in &self.action_btns {
                if pt_in_rect(&btn.rect, x, y) {
                    self.hover_btn = Some(btn.action);
                }
            }
            for (i, hit) in self.tab_hits.iter().enumerate() {
                if pt_in_rect(&hit.close_rect, x, y) {
                    self.hover_close = Some(i);
                    self.hover_tab = Some(i);
                } else if pt_in_rect(&hit.tab_rect, x, y) {
                    self.hover_tab = Some(i);
                }
            }
        } else if pt_in_rect(&self.term_rect(), x, y) && !self.tabs.is_empty() {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::SetCursor(LoadCursorW(
                    null_mut(),
                    IDC_IBEAM,
                ));
            }
        } else {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::SetCursor(LoadCursorW(
                    null_mut(),
                    IDC_ARROW,
                ));
            }
        }

        if old_state != (self.hover_tab, self.hover_close, self.hover_plus, self.hover_btn) {
            self.invalidate_chrome();
        }
    }

    fn handle_mouse_up(&mut self) {
        if self.dragging_scrollbar {
            self.dragging_scrollbar = false;
            unsafe { ReleaseCapture() };
            return;
        }
        if self.selecting {
            self.selecting = false;
            unsafe { ReleaseCapture() };
            if let Some(tab) = self.current_tab_mut() {
                if let Some(sel) = tab.selection {
                    if sel.anchor == sel.end {
                        tab.selection = None;
                    } else if self.config.copy_on_select {
                        self.copy_selection();
                    }
                }
            }
            self.invalidate();
        }
    }

    fn handle_middle_click(&mut self, x: i32, y: i32) {
        if y < self.top_bar_h() {
            for (i, hit) in self.tab_hits.clone().iter().enumerate() {
                if pt_in_rect(&hit.tab_rect, x, y) {
                    self.close_tab(i);
                    return;
                }
            }
        }
    }

    fn handle_right_click(&mut self, _x: i32, y: i32) {
        if y < self.top_bar_h() {
            return;
        }
        if is_key_down(VK_SHIFT) || !self.config.right_click_paste {
            self.show_context_menu();
            return;
        }
        if self.current_tab().and_then(|t| t.selection).is_some() {
            self.copy_selection();
            if let Some(tab) = self.current_tab_mut() {
                tab.selection = None;
            }
            self.invalidate();
        } else {
            self.paste_clipboard();
        }
    }

    fn handle_mouse_wheel(&mut self, delta: i16) {
        if is_key_down(VK_CONTROL) {
            self.adjust_font_size(if delta > 0 { 1 } else { -1 });
            return;
        }
        let lines = ((delta.abs() as usize) / 40).max(1) * 3;
        if let Some(tab) = self.current_tab_mut() {
            let max_sb = tab.terminal.state().scrollback_len();
            if delta > 0 {
                tab.scroll_offset = (tab.scroll_offset + lines).min(max_sb);
            } else {
                tab.scroll_offset = tab.scroll_offset.saturating_sub(lines);
            }
            self.invalidate();
        }
    }

    fn scroll_to_mouse_y(&mut self, y: i32) {
        let r = self.scrollbar_rect;
        let track_h = (r.bottom - r.top).max(1) as f64;
        let frac = ((y - r.top) as f64 / track_h).clamp(0.0, 1.0);
        if let Some(tab) = self.current_tab_mut() {
            let sb = tab.terminal.state().scrollback_len();
            tab.scroll_offset = ((1.0 - frac) * sb as f64).round() as usize;
            tab.clamp_scroll();
        }
        self.invalidate();
    }
}

fn cell_style(
    cell: &crate::terminal::Cell,
    selected: bool,
    cursor: bool,
) -> (COLORREF, COLORREF, bool, bool, bool, bool) {
    let bold = (cell.flags & FLAG_BOLD) != 0;
    let dim = (cell.flags & FLAG_DIM) != 0;
    let italic = (cell.flags & FLAG_ITALIC) != 0;
    let underline = (cell.flags & FLAG_UNDERLINE) != 0;
    let inverse = (cell.flags & FLAG_INVERSE) != 0;
    let strike = (cell.flags & FLAG_STRIKE) != 0;

    if cursor {
        return (theme::CURSOR_FG, theme::CURSOR_BG, bold, italic, underline, strike);
    }
    if selected {
        return (
            theme::SELECTION_FG,
            theme::SELECTION_BG,
            bold,
            italic,
            underline,
            strike,
        );
    }

    let mut fg = theme::resolve_color(cell.fg, true, bold);
    let mut bg = theme::resolve_color(cell.bg, false, false);
    if dim {
        fg = theme::dim_color(fg);
    }
    if inverse {
        std::mem::swap(&mut fg, &mut bg);
    }
    (fg, bg, bold, italic, underline, strike)
}

fn encode_special_key(
    vk: u16,
    ctrl: bool,
    shift: bool,
    alt: bool,
    app_cursor: bool,
) -> Option<Vec<u8>> {
    let mut mod_bits = 0u8;
    if shift {
        mod_bits |= 1;
    }
    if alt {
        mod_bits |= 2;
    }
    if ctrl {
        mod_bits |= 4;
    }
    let modifier = if mod_bits > 0 { Some(mod_bits + 1) } else { None };

    let csi_letter = |ch: char| -> Vec<u8> {
        if let Some(m) = modifier {
            format!("\x1b[1;{}{}", m, ch).into_bytes()
        } else if app_cursor && matches!(ch, 'A' | 'B' | 'C' | 'D') {
            format!("\x1bO{}", ch).into_bytes()
        } else {
            format!("\x1b[{}", ch).into_bytes()
        }
    };

    let csi_tilde = |code: u8| -> Vec<u8> {
        if let Some(m) = modifier {
            format!("\x1b[{};{}~", code, m).into_bytes()
        } else {
            format!("\x1b[{}~", code).into_bytes()
        }
    };

    match vk {
        VK_RETURN => Some(b"\r".to_vec()),
        VK_ESCAPE => Some(b"\x1b".to_vec()),
        VK_BACK => {
            if ctrl {
                Some(vec![0x08])
            } else if alt {
                Some(vec![0x1B, 0x7F])
            } else {
                Some(vec![0x7F])
            }
        }
        VK_TAB => {
            if shift {
                Some(b"\x1b[Z".to_vec())
            } else {
                Some(b"\t".to_vec())
            }
        }
        VK_UP => Some(csi_letter('A')),
        VK_DOWN => Some(csi_letter('B')),
        VK_RIGHT => Some(csi_letter('C')),
        VK_LEFT => Some(csi_letter('D')),
        VK_HOME => Some(csi_letter('H')),
        VK_END => Some(csi_letter('F')),
        VK_INSERT => Some(csi_tilde(2)),
        VK_DELETE => Some(csi_tilde(3)),
        VK_PRIOR => Some(csi_tilde(5)),
        VK_NEXT => Some(csi_tilde(6)),
        k if (VK_F1..=VK_F12).contains(&k) => {
            let idx = k - VK_F1;
            let seq = match idx {
                0 => return Some(if let Some(m) = modifier { format!("\x1b[1;{}P", m).into_bytes() } else { b"\x1bOP".to_vec() }),
                1 => return Some(if let Some(m) = modifier { format!("\x1b[1;{}Q", m).into_bytes() } else { b"\x1bOQ".to_vec() }),
                2 => return Some(if let Some(m) = modifier { format!("\x1b[1;{}R", m).into_bytes() } else { b"\x1bOR".to_vec() }),
                3 => return Some(if let Some(m) = modifier { format!("\x1b[1;{}S", m).into_bytes() } else { b"\x1bOS".to_vec() }),
                4 => 15,
                5 => 17,
                6 => 18,
                7 => 19,
                8 => 20,
                9 => 21,
                10 => 23,
                11 => 24,
                _ => return None,
            };
            Some(csi_tilde(seq))
        }
        _ => None,
    }
}

fn is_key_down(vk: u16) -> bool {
    unsafe { (GetKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

fn empty_rect() -> RECT {
    RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    }
}

fn pt_in_rect(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

#[inline]
fn fill_solid(dc: HDC, rect: &RECT, color: COLORREF) {
    unsafe {
        let br = GetStockObject(DC_BRUSH as i32) as HBRUSH;
        SetDCBrushColor(dc, color);
        FillRect(dc, rect, br);
    }
}

fn draw_rect_outline(dc: HDC, rect: &RECT, color: COLORREF) {
    unsafe {
        let old = SelectObject(dc, GetStockObject(DC_PEN as i32));
        SetDCPenColor(dc, color);
        MoveToEx(dc, rect.left, rect.top, null_mut());
        LineTo(dc, rect.right - 1, rect.top);
        LineTo(dc, rect.right - 1, rect.bottom - 1);
        LineTo(dc, rect.left, rect.bottom - 1);
        LineTo(dc, rect.left, rect.top);
        SelectObject(dc, old);
    }
}

fn draw_dot(dc: HDC, x: i32, y: i32, d: i32, color: COLORREF) {
    unsafe {
        let old_br = SelectObject(dc, GetStockObject(DC_BRUSH as i32));
        let old_pen = SelectObject(dc, GetStockObject(DC_PEN as i32));
        SetDCBrushColor(dc, color);
        SetDCPenColor(dc, color);
        Ellipse(dc, x, y, x + d, y + d);
        SelectObject(dc, old_br);
        SelectObject(dc, old_pen);
    }
}

fn draw_text_single(dc: HDC, text: &str, rect: &RECT, color: COLORREF, flags: u32) {
    let wide = to_wide(text);
    let mut r = *rect;
    unsafe {
        SetTextColor(dc, color);
        DrawTextW(
            dc,
            wide.as_ptr(),
            (wide.len() as i32) - 1,
            &mut r,
            flags | DT_SINGLELINE | DT_NOPREFIX,
        );
    }
}

fn lparam_xy(lparam: LPARAM) -> (i32, i32) {
    let x = (lparam & 0xFFFF) as i16 as i32;
    let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
    (x, y)
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &mut *ptr;

    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            app.paint();
            return 0;
        }
        WM_SIZE => {
            app.client_w = (lparam & 0xFFFF) as i16 as i32;
            app.client_h = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            app.resize_all_tabs();
            app.invalidate();
            return 0;
        }
        WM_DPICHANGED => {
            app.dpi = (wparam & 0xFFFF) as u32;
            app.rebuild_fonts();
            app.invalidate();
            return 0;
        }
        WM_APP_NET_EVENT => {
            app.process_network_events();
            return 0;
        }
        WM_APP_OPEN_STARTUP_DIALOG => {
            app.open_connect_dialog();
            return 0;
        }
        WM_TIMER => {
            if wparam == TIMER_CURSOR_BLINK {
                app.cursor_blink_on = !app.cursor_blink_on;
                // Periodically flush buffered session loggers on idle tick
                for tab in &mut app.tabs {
                    tab.logger.flush();
                }
                if !app.tabs.is_empty() {
                    app.invalidate_term_incremental();
                }
            } else if wparam == TIMER_RENDER_COALESCE {
                KillTimer(hwnd, TIMER_RENDER_COALESCE);
                app.render_timer_armed = false;
                if app.chrome_dirty {
                    InvalidateRect(hwnd, null(), 0);
                } else {
                    let mut r = app.term_rect();
                    r.right = app.client_w;
                    InvalidateRect(hwnd, &r, 0);
                }
            }
            return 0;
        }
        WM_SETFOCUS => {
            app.focused = true;
            app.cursor_blink_on = true;
            app.invalidate_term_incremental();
            return 0;
        }
        WM_KILLFOCUS => {
            app.focused = false;
            app.invalidate_term_incremental();
            return 0;
        }
        WM_IME_STARTCOMPOSITION => {
            app.update_ime_position();
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        WM_KEYDOWN => {
            if app.handle_key_down(wparam as u16, false) {
                return 0;
            }
        }
        WM_SYSKEYDOWN => {
            // Allow Alt+F4 to close window normally
            if (wparam as u16) == 0x73 {
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            if app.handle_key_down(wparam as u16, true) {
                return 0;
            }
        }
        WM_CHAR => {
            app.handle_char(wparam as u16);
            return 0;
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_xy(lparam);
            app.handle_mouse_down(x, y);
            return 0;
        }
        WM_LBUTTONDBLCLK => {
            let (x, y) = lparam_xy(lparam);
            app.handle_double_click(x, y);
            return 0;
        }
        WM_MOUSEMOVE => {
            let (x, y) = lparam_xy(lparam);
            app.handle_mouse_move(x, y);
            return 0;
        }
        WM_LBUTTONUP => {
            app.handle_mouse_up();
            return 0;
        }
        WM_MBUTTONDOWN => {
            let (x, y) = lparam_xy(lparam);
            app.handle_middle_click(x, y);
            return 0;
        }
        WM_RBUTTONUP => {
            let (x, y) = lparam_xy(lparam);
            app.handle_right_click(x, y);
            return 0;
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xFFFF) as i16;
            app.handle_mouse_wheel(delta);
            return 0;
        }
        WM_CLOSE => {
            for tab in &mut app.tabs {
                tab.disconnect();
                tab.logger.stop();
            }
            windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
            return 0;
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}
