use crate::i18n::{Lang, Strings};
use crate::session::{
    default_log_dir, generate_id, AppConfig, AuthMethod, Protocol, SessionProfile,
};
use crate::ui::win32_util::{browse_key_file, from_wide_slice, load_app_icons, scale_dpi, to_wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_BTNFACE,
    DEFAULT_CHARSET, DEFAULT_PITCH, FF_SWISS, FW_NORMAL, FW_SEMIBOLD, HBRUSH, HFONT,
    OUT_DEFAULT_PRECIS,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetActiveWindow, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, IsDialogMessageW, LoadCursorW, MessageBoxW,
    RegisterClassExW, SendMessageW, SetWindowLongPtrW, SetWindowTextW, ShowWindow,
    TranslateMessage, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON,
    CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBN_SELCHANGE, CBS_DROPDOWNLIST, CS_HREDRAW,
    CS_VREDRAW, ES_AUTOHSCROLL, ES_NUMBER, ES_PASSWORD, GWLP_USERDATA, IDC_ARROW, LBN_DBLCLK,
    LBN_SELCHANGE, LBS_NOTIFY, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL,
    MB_ICONWARNING, MB_OK, MSG, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_SETFONT, WNDCLASSEXW,
    WS_CAPTION, WS_CHILD, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME, WS_POPUP, WS_SYSMENU, WS_TABSTOP,
    WS_VISIBLE, WS_VSCROLL,
};

const ID_LIST_SESSIONS: i32 = 1001;
const ID_BTN_NEW: i32 = 1002;
const ID_BTN_DUP: i32 = 1003;
const ID_BTN_DEL: i32 = 1004;

const ID_EDIT_NAME: i32 = 1010;
const ID_COMBO_PROTO: i32 = 1011;
const ID_EDIT_HOST: i32 = 1012;
const ID_EDIT_PORT: i32 = 1013;
const ID_EDIT_USER: i32 = 1014;
const ID_COMBO_AUTH: i32 = 1015;
const ID_EDIT_PASS: i32 = 1016;
const ID_CHK_SAVEPASS: i32 = 1017;
const ID_EDIT_KEYPATH: i32 = 1018;
const ID_BTN_BROWSE: i32 = 1019;
const ID_CHK_AUTOLOG: i32 = 1020;
const ID_EDIT_LOGDIR: i32 = 1021;
const ID_CHK_KEEPALIVE: i32 = 1022;
const ID_EDIT_KEEPALIVE_SECS: i32 = 1023;

const ID_BTN_SAVE: i32 = 1030;
const ID_BTN_CONNECT: i32 = 1031;
const ID_BTN_CANCEL: i32 = 1032;

pub struct ConnectDialogResult {
    pub profile: SessionProfile,
    pub password: String,
}

struct DialogState {
    config: *mut AppConfig,
    strings: &'static Strings,
    current_id: String,
    result: Option<ConnectDialogResult>,
    done: bool,
    hwnd: HWND,
    // Controls
    list_sessions: HWND,
    edit_name: HWND,
    combo_proto: HWND,
    edit_host: HWND,
    edit_port: HWND,
    edit_user: HWND,
    combo_auth: HWND,
    edit_pass: HWND,
    chk_savepass: HWND,
    edit_keypath: HWND,
    btn_browse: HWND,
    chk_autolog: HWND,
    edit_logdir: HWND,
    chk_keepalive: HWND,
    edit_keepalive_secs: HWND,
}

static DIALOG_CLASS_REGISTERED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

fn ensure_dialog_class(hinst: HINSTANCE) {
    if DIALOG_CLASS_REGISTERED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let class_name = to_wide("StarTConnectDialog");
    let (icon_big, icon_small) = load_app_icons(hinst);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(dialog_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: icon_big,
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        hbrBackground: (COLOR_BTNFACE + 1) as usize as HBRUSH,
        lpszMenuName: null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: icon_small,
    };
    unsafe {
        RegisterClassExW(&wc);
    }
}

pub fn show_connect_dialog(
    owner: HWND,
    config: &mut AppConfig,
) -> Option<ConnectDialogResult> {
    let hinst = unsafe { GetModuleHandleW(null()) };
    ensure_dialog_class(hinst);

    let dpi = unsafe {
        let d = GetDpiForWindow(owner);
        if d == 0 { 96 } else { d }
    };
    let s = |v: i32| scale_dpi(v, dpi);

    let dlg_w = s(680);
    let dlg_h = s(500);

    let mut owner_rect: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetWindowRect(owner, &mut owner_rect) };
    let x = owner_rect.left + ((owner_rect.right - owner_rect.left) - dlg_w) / 2;
    let y = owner_rect.top + ((owner_rect.bottom - owner_rect.top) - dlg_h) / 2;

    let lang = Lang::from_config(&config.language);
    let tr = lang.strings();

    let class_name = to_wide("StarTConnectDialog");
    let title = to_wide(tr.dlg_title);

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_DLGMODALFRAME,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            x.max(20),
            y.max(20),
            dlg_w,
            dlg_h,
            owner,
            null_mut(),
            hinst,
            null_mut(),
        )
    };
    if hwnd.is_null() {
        return None;
    }

    let font_face = to_wide(lang.ui_font_name());
    let font_ui = unsafe {
        CreateFontW(
            -s(14),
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
            font_face.as_ptr(),
        )
    };
    let font_bold = unsafe {
        CreateFontW(
            -s(14),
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
            font_face.as_ptr(),
        )
    };

    let create_ctrl = |ex: u32,
                       cls: &str,
                       text: &str,
                       style: u32,
                       cx: i32,
                       cy: i32,
                       cw: i32,
                       ch: i32,
                       id: i32,
                       font: HFONT| -> HWND {
        let cls_w = to_wide(cls);
        let txt_w = to_wide(text);
        let h = unsafe {
            CreateWindowExW(
                ex,
                cls_w.as_ptr(),
                txt_w.as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                s(cx),
                s(cy),
                s(cw),
                s(ch),
                hwnd,
                id as usize as _,
                hinst,
                null_mut(),
            )
        };
        unsafe {
            SendMessageW(h, WM_SETFONT, font as WPARAM, 1);
        }
        h
    };

    // Left Pane: Saved Sessions
    create_ctrl(0, "STATIC", tr.dlg_saved_sessions, 0, 14, 12, 220, 20, 0, font_bold);
    let list_sessions = create_ctrl(
        WS_EX_CLIENTEDGE,
        "LISTBOX",
        "",
        WS_VSCROLL | WS_TABSTOP | LBS_NOTIFY as u32,
        14,
        36,
        220,
        364,
        ID_LIST_SESSIONS,
        font_ui,
    );
    create_ctrl(0, "BUTTON", tr.dlg_btn_new, WS_TABSTOP | BS_PUSHBUTTON as u32, 14, 408, 74, 28, ID_BTN_NEW, font_ui);
    create_ctrl(0, "BUTTON", tr.dlg_btn_dup, WS_TABSTOP | BS_PUSHBUTTON as u32, 92, 408, 68, 28, ID_BTN_DUP, font_ui);
    create_ctrl(0, "BUTTON", tr.dlg_btn_del, WS_TABSTOP | BS_PUSHBUTTON as u32, 164, 408, 70, 28, ID_BTN_DEL, font_ui);

    // Right Pane: Connection Form
    let rx = 250;
    let fx = 342;
    let fw = 306;

    create_ctrl(0, "STATIC", tr.dlg_conn_settings, 0, rx, 12, 200, 20, 0, font_bold);

    create_ctrl(0, "STATIC", tr.dlg_lbl_name, 0, rx, 42, 88, 20, 0, font_ui);
    let edit_name = create_ctrl(WS_EX_CLIENTEDGE, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, fx, 38, fw, 24, ID_EDIT_NAME, font_ui);

    create_ctrl(0, "STATIC", tr.dlg_lbl_proto, 0, rx, 76, 88, 20, 0, font_ui);
    let combo_proto = create_ctrl(0, "COMBOBOX", "", WS_TABSTOP | CBS_DROPDOWNLIST as u32, fx, 72, 130, 120, ID_COMBO_PROTO, font_ui);

    create_ctrl(0, "STATIC", tr.dlg_lbl_host, 0, rx, 110, 88, 20, 0, font_ui);
    let edit_host = create_ctrl(WS_EX_CLIENTEDGE, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, fx, 106, 204, 24, ID_EDIT_HOST, font_ui);
    create_ctrl(0, "STATIC", tr.dlg_lbl_port, 0, 554, 110, 38, 20, 0, font_ui);
    let edit_port = create_ctrl(WS_EX_CLIENTEDGE, "EDIT", "22", WS_TABSTOP | ES_AUTOHSCROLL as u32 | ES_NUMBER as u32, 594, 106, 54, 24, ID_EDIT_PORT, font_ui);

    create_ctrl(0, "STATIC", tr.dlg_lbl_user, 0, rx, 144, 88, 20, 0, font_ui);
    let edit_user = create_ctrl(WS_EX_CLIENTEDGE, "EDIT", "root", WS_TABSTOP | ES_AUTOHSCROLL as u32, fx, 140, fw, 24, ID_EDIT_USER, font_ui);

    create_ctrl(0, "STATIC", tr.dlg_lbl_auth, 0, rx, 178, 88, 20, 0, font_ui);
    let combo_auth = create_ctrl(0, "COMBOBOX", "", WS_TABSTOP | CBS_DROPDOWNLIST as u32, fx, 174, fw, 120, ID_COMBO_AUTH, font_ui);

    create_ctrl(0, "STATIC", tr.dlg_lbl_pass, 0, rx, 212, 88, 20, 0, font_ui);
    let edit_pass = create_ctrl(WS_EX_CLIENTEDGE, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32 | ES_PASSWORD as u32, fx, 208, fw, 24, ID_EDIT_PASS, font_ui);

    let chk_savepass = create_ctrl(0, "BUTTON", tr.dlg_chk_savepass, WS_TABSTOP | BS_AUTOCHECKBOX as u32, fx, 238, fw, 22, ID_CHK_SAVEPASS, font_ui);

    create_ctrl(0, "STATIC", tr.dlg_lbl_keyfile, 0, rx, 272, 88, 20, 0, font_ui);
    let edit_keypath = create_ctrl(WS_EX_CLIENTEDGE, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, fx, 268, 224, 24, ID_EDIT_KEYPATH, font_ui);
    let btn_browse = create_ctrl(0, "BUTTON", tr.dlg_btn_browse, WS_TABSTOP | BS_PUSHBUTTON as u32, 572, 267, 76, 26, ID_BTN_BROWSE, font_ui);

    let chk_keepalive = create_ctrl(0, "BUTTON", tr.dlg_chk_keepalive, WS_TABSTOP | BS_AUTOCHECKBOX as u32, fx, 304, 212, 22, ID_CHK_KEEPALIVE, font_ui);
    create_ctrl(0, "STATIC", tr.dlg_lbl_secs, 0, 624, 306, 26, 20, 0, font_ui);
    let edit_keepalive_secs = create_ctrl(WS_EX_CLIENTEDGE, "EDIT", "30", WS_TABSTOP | ES_AUTOHSCROLL as u32 | ES_NUMBER as u32, 560, 302, 58, 24, ID_EDIT_KEEPALIVE_SECS, font_ui);

    let chk_autolog = create_ctrl(0, "BUTTON", tr.dlg_chk_autolog, WS_TABSTOP | BS_AUTOCHECKBOX as u32, fx, 336, fw, 22, ID_CHK_AUTOLOG, font_ui);

    create_ctrl(0, "STATIC", tr.dlg_lbl_logdir, 0, rx, 368, 88, 20, 0, font_ui);
    let edit_logdir = create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        &default_log_dir().to_string_lossy(),
        WS_TABSTOP | ES_AUTOHSCROLL as u32,
        fx,
        364,
        fw,
        24,
        ID_EDIT_LOGDIR,
        font_ui,
    );

    // Action buttons
    create_ctrl(0, "BUTTON", tr.dlg_btn_save, WS_TABSTOP | BS_PUSHBUTTON as u32, 250, 408, 108, 32, ID_BTN_SAVE, font_ui);
    create_ctrl(0, "BUTTON", tr.dlg_btn_connect, WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 442, 408, 114, 32, ID_BTN_CONNECT, font_bold);
    create_ctrl(0, "BUTTON", tr.dlg_btn_cancel, WS_TABSTOP | BS_PUSHBUTTON as u32, 564, 408, 84, 32, ID_BTN_CANCEL, font_ui);

    // Populate combo boxes
    unsafe {
        let ssh_s = to_wide("SSH");
        let tel_s = to_wide("Telnet");
        SendMessageW(combo_proto, CB_ADDSTRING, 0, ssh_s.as_ptr() as LPARAM);
        SendMessageW(combo_proto, CB_ADDSTRING, 0, tel_s.as_ptr() as LPARAM);
        SendMessageW(combo_proto, CB_SETCURSEL, 0, 0);

        let a_pw = to_wide(tr.dlg_auth_pw);
        let a_pk = to_wide(tr.dlg_auth_key);
        SendMessageW(combo_auth, CB_ADDSTRING, 0, a_pw.as_ptr() as LPARAM);
        SendMessageW(combo_auth, CB_ADDSTRING, 0, a_pk.as_ptr() as LPARAM);
        SendMessageW(combo_auth, CB_SETCURSEL, 0, 0);
    }

    set_checked(chk_keepalive, true);

    let mut state = Box::new(DialogState {
        config: config as *mut AppConfig,
        strings: tr,
        current_id: generate_id(),
        result: None,
        done: false,
        hwnd,
        list_sessions,
        edit_name,
        combo_proto,
        edit_host,
        edit_port,
        edit_user,
        combo_auth,
        edit_pass,
        chk_savepass,
        edit_keypath,
        btn_browse,
        chk_autolog,
        edit_logdir,
        chk_keepalive,
        edit_keepalive_secs,
    });

    state.refresh_session_list(None);
    if !config.sessions.is_empty() {
        unsafe { SendMessageW(list_sessions, LB_SETCURSEL, 0, 0) };
        let first = config.sessions[0].clone();
        state.load_profile_into_form(&first);
    } else {
        state.update_field_enable_states();
    }

    let state_ptr = &mut *state as *mut DialogState;
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        EnableWindow(owner, 0);
        ShowWindow(hwnd, SW_SHOW);
        SetFocus(edit_host);
    }

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    while !state.done {
        let ret = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
        if ret <= 0 {
            break;
        }
        if unsafe { IsDialogMessageW(hwnd, &msg) } == 0 {
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    unsafe {
        EnableWindow(owner, 1);
        SetActiveWindow(owner);
        if !hwnd.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            DestroyWindow(hwnd);
        }
        DeleteObject(font_ui as _);
        DeleteObject(font_bold as _);
    }

    state.result
}

impl DialogState {
    fn config_mut(&mut self) -> &mut AppConfig {
        unsafe { &mut *self.config }
    }

    fn refresh_session_list(&mut self, select_id: Option<&str>) {
        unsafe {
            SendMessageW(self.list_sessions, LB_RESETCONTENT, 0, 0);
        }
        let sessions = self.config_mut().sessions.clone();
        let mut sel_idx: Option<usize> = None;
        for (i, s) in sessions.iter().enumerate() {
            let label = format!("[{}] {} ({}:{})", s.protocol.label(), s.display_title(), s.host, s.port);
            let wide = to_wide(&label);
            unsafe {
                SendMessageW(self.list_sessions, LB_ADDSTRING, 0, wide.as_ptr() as LPARAM);
            }
            if select_id == Some(s.id.as_str()) {
                sel_idx = Some(i);
            }
        }
        if let Some(idx) = sel_idx {
            unsafe {
                SendMessageW(self.list_sessions, LB_SETCURSEL, idx, 0);
            }
        }
    }

    fn load_profile_into_form(&mut self, p: &SessionProfile) {
        self.current_id = p.id.clone();
        set_text(self.edit_name, &p.name);
        unsafe {
            SendMessageW(
                self.combo_proto,
                CB_SETCURSEL,
                if p.protocol == Protocol::Ssh { 0 } else { 1 },
                0,
            );
        }
        set_text(self.edit_host, &p.host);
        set_text(self.edit_port, &p.port.to_string());
        set_text(self.edit_user, &p.username);
        unsafe {
            SendMessageW(
                self.combo_auth,
                CB_SETCURSEL,
                if p.auth_method == AuthMethod::Password { 0 } else { 1 },
                0,
            );
        }
        let plain_pw = p.get_password_plain();
        set_text(self.edit_pass, &plain_pw);
        set_checked(self.chk_savepass, p.save_password);
        set_text(self.edit_keypath, &p.private_key_path);
        set_checked(self.chk_keepalive, p.keepalive_enabled);
        let ka_secs = if p.keepalive_interval_secs == 0 {
            30
        } else {
            p.keepalive_interval_secs
        };
        set_text(self.edit_keepalive_secs, &ka_secs.to_string());
        set_checked(self.chk_autolog, p.auto_log);
        let ld = if p.log_dir.trim().is_empty() {
            default_log_dir().to_string_lossy().to_string()
        } else {
            p.log_dir.clone()
        };
        set_text(self.edit_logdir, &ld);
        self.update_field_enable_states();
    }

    fn read_form(&self) -> (SessionProfile, String) {
        let proto_idx = unsafe { SendMessageW(self.combo_proto, CB_GETCURSEL, 0, 0) };
        let protocol = if proto_idx == 1 {
            Protocol::Telnet
        } else {
            Protocol::Ssh
        };
        let auth_idx = unsafe { SendMessageW(self.combo_auth, CB_GETCURSEL, 0, 0) };
        let key_path = get_text(self.edit_keypath).trim().trim_matches('"').to_string();
        let password = get_text(self.edit_pass);
        let auth_method = if auth_idx == 1 || (!key_path.is_empty() && password.is_empty()) {
            AuthMethod::PrivateKey
        } else {
            AuthMethod::Password
        };
        let port = get_text(self.edit_port)
            .trim()
            .parse::<u16>()
            .unwrap_or_else(|_| protocol.default_port());
        let save_password = is_checked(self.chk_savepass);
        let keepalive_enabled = is_checked(self.chk_keepalive);
        let keepalive_interval_secs = get_text(self.edit_keepalive_secs)
            .trim()
            .parse::<u32>()
            .unwrap_or(30)
            .clamp(5, 3600);

        let mut profile = SessionProfile {
            id: self.current_id.clone(),
            name: get_text(self.edit_name).trim().to_string(),
            protocol,
            host: get_text(self.edit_host).trim().to_string(),
            port,
            username: get_text(self.edit_user).trim().to_string(),
            auth_method,
            encrypted_password: String::new(),
            private_key_path: key_path,
            save_password,
            auto_log: is_checked(self.chk_autolog),
            log_dir: get_text(self.edit_logdir).trim().to_string(),
            term_type: "xterm-256color".to_string(),
            keepalive_enabled,
            keepalive_interval_secs,
        };
        profile.set_password_plain(&password);
        (profile, password)
    }

    fn update_field_enable_states(&self) {
        let is_ssh = unsafe { SendMessageW(self.combo_proto, CB_GETCURSEL, 0, 0) } != 1;
        let ka_on = is_checked(self.chk_keepalive);
        unsafe {
            EnableWindow(self.edit_user, if is_ssh { 1 } else { 0 });
            EnableWindow(self.combo_auth, if is_ssh { 1 } else { 0 });
            EnableWindow(self.edit_pass, if is_ssh { 1 } else { 0 });
            EnableWindow(self.chk_savepass, if is_ssh { 1 } else { 0 });
            // Always allow picking a .pem/.ppk key file in SSH mode (auto-selects PrivateKey auth)
            EnableWindow(self.edit_keypath, if is_ssh { 1 } else { 0 });
            EnableWindow(self.btn_browse, if is_ssh { 1 } else { 0 });
            EnableWindow(self.edit_keepalive_secs, if ka_on { 1 } else { 0 });
        }
    }

    fn try_connect(&mut self) {
        let (profile, password) = self.read_form();
        if profile.host.is_empty() {
            let msg = to_wide(self.strings.dlg_alert_host_connect);
            let cap = to_wide(self.strings.dlg_alert_title);
            unsafe { MessageBoxW(self.hwnd, msg.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONWARNING) };
            unsafe { SetFocus(self.edit_host) };
            return;
        }
        if profile.protocol == Protocol::Ssh
            && profile.auth_method == AuthMethod::PrivateKey
            && profile.private_key_path.is_empty()
        {
            let msg = to_wide(self.strings.dlg_alert_key_required);
            let cap = to_wide(self.strings.dlg_alert_title);
            unsafe { MessageBoxW(self.hwnd, msg.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONWARNING) };
            return;
        }
        self.result = Some(ConnectDialogResult { profile, password });
        self.done = true;
    }
}

fn set_text(hwnd: HWND, text: &str) {
    let wide = to_wide(text);
    unsafe {
        SetWindowTextW(hwnd, wide.as_ptr());
    }
}

fn get_text(hwnd: HWND) -> String {
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    unsafe {
        GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    }
    from_wide_slice(&buf)
}

fn is_checked(hwnd: HWND) -> bool {
    unsafe { SendMessageW(hwnd, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED }
}

fn set_checked(hwnd: HWND, checked: bool) {
    unsafe {
        SendMessageW(
            hwnd,
            BM_SETCHECK,
            if checked { BST_CHECKED } else { BST_UNCHECKED } as WPARAM,
            0,
        );
    }
}

unsafe extern "system" fn dialog_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(hwnd, GWLP_USERDATA)
        as *mut DialogState;

    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *ptr;

    match msg {
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            match id {
                ID_LIST_SESSIONS => {
                    let sel = SendMessageW(st.list_sessions, LB_GETCURSEL, 0, 0);
                    if sel >= 0 {
                        let idx = sel as usize;
                        if let Some(p) = st.config_mut().sessions.get(idx).cloned() {
                            if code == LBN_SELCHANGE {
                                st.load_profile_into_form(&p);
                            } else if code == LBN_DBLCLK {
                                st.load_profile_into_form(&p);
                                st.try_connect();
                            }
                        }
                    }
                }
                ID_COMBO_PROTO if code == CBN_SELCHANGE => {
                    let proto_idx = SendMessageW(st.combo_proto, CB_GETCURSEL, 0, 0);
                    let cur_port = get_text(st.edit_port);
                    if proto_idx == 1 && (cur_port == "22" || cur_port.is_empty()) {
                        set_text(st.edit_port, "23");
                    } else if proto_idx == 0 && (cur_port == "23" || cur_port.is_empty()) {
                        set_text(st.edit_port, "22");
                    }
                    st.update_field_enable_states();
                }
                ID_COMBO_AUTH if code == CBN_SELCHANGE => {
                    st.update_field_enable_states();
                }
                ID_BTN_NEW => {
                    let fresh = SessionProfile::default();
                    st.load_profile_into_form(&fresh);
                    SendMessageW(st.list_sessions, LB_SETCURSEL, usize::MAX, 0);
                    SetFocus(st.edit_name);
                }
                ID_BTN_DUP => {
                    let (mut p, _) = st.read_form();
                    p.id = generate_id();
                    if !p.name.is_empty() {
                        p.name.push_str(st.strings.dlg_dup_suffix);
                    }
                    let id_clone = p.id.clone();
                    st.config_mut().upsert_session(p.clone());
                    let _ = st.config_mut().save();
                    st.refresh_session_list(Some(&id_clone));
                    st.load_profile_into_form(&p);
                }
                ID_BTN_DEL => {
                    let sel = SendMessageW(st.list_sessions, LB_GETCURSEL, 0, 0);
                    if sel >= 0 {
                        let idx = sel as usize;
                        if let Some(p) = st.config_mut().sessions.get(idx).cloned() {
                            st.config_mut().delete_session(&p.id);
                            let _ = st.config_mut().save();
                            st.refresh_session_list(None);
                            if let Some(first) = st.config_mut().sessions.first().cloned() {
                                SendMessageW(st.list_sessions, LB_SETCURSEL, 0, 0);
                                st.load_profile_into_form(&first);
                            } else {
                                let fresh = SessionProfile::default();
                                st.load_profile_into_form(&fresh);
                            }
                        }
                    }
                }
                ID_BTN_BROWSE => {
                    if let Some(path) = browse_key_file(hwnd, st.strings.browse_key_title) {
                        set_text(st.edit_keypath, &path);
                        // Automatically switch auth mode to Private Key when a key file is selected
                        SendMessageW(st.combo_auth, CB_SETCURSEL, 1, 0);
                        st.update_field_enable_states();
                    }
                }
                ID_CHK_KEEPALIVE => {
                    st.update_field_enable_states();
                }
                ID_BTN_SAVE => {
                    let (profile, _) = st.read_form();
                    if profile.host.is_empty() {
                        let msg = to_wide(st.strings.dlg_alert_host_save);
                        let cap = to_wide(st.strings.dlg_alert_title);
                        MessageBoxW(hwnd, msg.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONWARNING);
                        return 0;
                    }
                    let saved_id = profile.id.clone();
                    st.config_mut().upsert_session(profile);
                    let _ = st.config_mut().save();
                    st.refresh_session_list(Some(&saved_id));
                }
                // Enter key maps to IDOK (1) in IsDialogMessageW when BS_DEFPUSHBUTTON is active
                ID_BTN_CONNECT | 1 => {
                    st.try_connect();
                }
                // Escape key maps to IDCANCEL (2) in IsDialogMessageW
                ID_BTN_CANCEL | 2 => {
                    st.result = None;
                    st.done = true;
                }
                _ => {}
            }
            return 0;
        }
        WM_CLOSE => {
            st.result = None;
            st.done = true;
            return 0;
        }
        WM_DESTROY => {
            st.done = true;
            return 0;
        }
        _ => {}
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}
