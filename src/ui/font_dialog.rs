use crate::i18n::Lang;
use crate::ui::theme;
use crate::ui::win32_util::{from_wide_slice, load_app_icons, scale_dpi, to_wide};
use std::collections::BTreeSet;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    EnumFontFamiliesExW, FillRect, GetDC, InvalidateRect, ReleaseDC, SelectObject, SetBkColor,
    SetBkMode, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_BTNFACE,
    DEFAULT_CHARSET, DEFAULT_PITCH, DT_LEFT, DT_NOPREFIX, FF_MODERN, FF_SWISS, FIXED_PITCH,
    FW_NORMAL, FW_SEMIBOLD, HBRUSH, HFONT, LOGFONTW, OUT_DEFAULT_PRECIS, PAINTSTRUCT, TEXTMETRICW,
    TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetActiveWindow, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, IsDialogMessageW,
    LoadCursorW, RegisterClassExW, SendMessageW, SetWindowLongPtrW, SetWindowTextW, ShowWindow,
    TranslateMessage, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON,
    CS_HREDRAW, CS_VREDRAW, EN_CHANGE, ES_AUTOHSCROLL, ES_NUMBER, GWLP_USERDATA, IDC_ARROW,
    LBN_DBLCLK, LBN_SELCHANGE, LBS_NOTIFY, LB_ADDSTRING, LB_GETCURSEL, LB_GETTEXT, LB_GETTEXTLEN,
    LB_RESETCONTENT, LB_SETCURSEL, MSG, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_PAINT,
    WM_SETFONT, WNDCLASSEXW, WS_CAPTION, WS_CHILD, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME, WS_POPUP,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

const ID_LIST_FONTS: i32 = 3001;
const ID_LIST_SIZES: i32 = 3002;
const ID_EDIT_SIZE: i32 = 3003;
const ID_CHK_ALL_FONTS: i32 = 3004;
const ID_BTN_RESET: i32 = 3005;
const ID_BTN_OK: i32 = 3006;
const ID_BTN_CANCEL: i32 = 3007;

const PRESET_SIZES: &[i32] = &[8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 20, 22, 24, 28, 32];

const PREFERRED_MONO: &[&str] = &[
    "Cascadia Mono",
    "Cascadia Code",
    "D2Coding",
    "Consolas",
    "NanumGothicCoding",
    "JetBrains Mono",
    "Fira Code",
    "Hack",
    "DejaVu Sans Mono",
    "Ubuntu Mono",
    "Source Code Pro",
    "Courier New",
    "GulimChe",
];

pub struct FontDialogResult {
    pub font_name: String,
    pub font_size: i32,
}

struct FontDialogState {
    hwnd: HWND,
    dpi: u32,
    selected_name: String,
    selected_size: i32,
    mono_fonts: Vec<String>,
    all_fonts: Vec<String>,
    show_all: bool,
    preview_rect: RECT,
    preview_font: HFONT,
    updating_size: bool,
    result: Option<FontDialogResult>,
    done: bool,
    list_fonts: HWND,
    list_sizes: HWND,
    edit_size: HWND,
    chk_all: HWND,
}

struct EnumCollector {
    mono: BTreeSet<String>,
    all: BTreeSet<String>,
}

unsafe extern "system" fn enum_font_proc(
    lpelfe: *const LOGFONTW,
    _lpntme: *const TEXTMETRICW,
    _font_type: u32,
    lparam: LPARAM,
) -> i32 {
    if lpelfe.is_null() || lparam == 0 {
        return 1;
    }
    let col = &mut *(lparam as *mut EnumCollector);
    let lf = &*lpelfe;
    let name = from_wide_slice(&lf.lfFaceName);
    if name.is_empty() || name.starts_with('@') {
        return 1;
    }
    let pitch = lf.lfPitchAndFamily & 0x03;
    if pitch == FIXED_PITCH as u8 {
        col.mono.insert(name.clone());
    }
    col.all.insert(name);
    1
}

fn enumerate_system_fonts(hwnd: HWND) -> (Vec<String>, Vec<String>) {
    let mut col = EnumCollector {
        mono: BTreeSet::new(),
        all: BTreeSet::new(),
    };
    unsafe {
        let hdc = GetDC(hwnd);
        if !hdc.is_null() {
            let mut lf: LOGFONTW = std::mem::zeroed();
            lf.lfCharSet = DEFAULT_CHARSET as u8;
            EnumFontFamiliesExW(
                hdc,
                &lf,
                Some(enum_font_proc),
                &mut col as *mut EnumCollector as LPARAM,
                0,
            );
            ReleaseDC(hwnd, hdc);
        }
    }

    let mut mono_sorted = Vec::with_capacity(col.mono.len());
    for &pref in PREFERRED_MONO {
        if col.mono.remove(pref) {
            mono_sorted.push(pref.to_string());
        }
    }
    mono_sorted.extend(col.mono);
    if mono_sorted.is_empty() {
        mono_sorted.push("Consolas".to_string());
        mono_sorted.push("Courier New".to_string());
    }

    let all_sorted: Vec<String> = col.all.into_iter().collect();
    (mono_sorted, all_sorted)
}

static FONT_DIALOG_CLASS_REGISTERED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

fn ensure_font_dialog_class(hinst: HINSTANCE) {
    if FONT_DIALOG_CLASS_REGISTERED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let class_name = to_wide("StarTFontDialog");
    let (icon_big, icon_small) = load_app_icons(hinst);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(font_dialog_wnd_proc),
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

pub fn show_font_dialog(
    owner: HWND,
    lang: Lang,
    current_font: &str,
    current_size: i32,
) -> Option<FontDialogResult> {
    let hinst = unsafe { GetModuleHandleW(null()) };
    ensure_font_dialog_class(hinst);

    let dpi = unsafe {
        let d = GetDpiForWindow(owner);
        if d == 0 { 96 } else { d }
    };
    let s = |v: i32| scale_dpi(v, dpi);
    let tr = lang.strings();

    let dlg_w = s(480);
    let dlg_h = s(430);

    let mut owner_rect: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetWindowRect(owner, &mut owner_rect) };
    let x = owner_rect.left + ((owner_rect.right - owner_rect.left) - dlg_w) / 2;
    let y = owner_rect.top + ((owner_rect.bottom - owner_rect.top) - dlg_h) / 2;

    let class_name = to_wide("StarTFontDialog");
    let title = to_wide(tr.font_dlg_title);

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
        unsafe { SendMessageW(h, WM_SETFONT, font as WPARAM, 1) };
        h
    };

    create_ctrl(0, "STATIC", tr.font_lbl_family, 0, 16, 12, 280, 20, 0, font_bold);
    let list_fonts = create_ctrl(
        WS_EX_CLIENTEDGE,
        "LISTBOX",
        "",
        WS_VSCROLL | WS_TABSTOP | LBS_NOTIFY as u32,
        16,
        36,
        304,
        172,
        ID_LIST_FONTS,
        font_ui,
    );

    create_ctrl(0, "STATIC", tr.font_lbl_size, 0, 334, 12, 114, 20, 0, font_bold);
    let edit_size = create_ctrl(
        WS_EX_CLIENTEDGE,
        "EDIT",
        &current_size.to_string(),
        WS_TABSTOP | ES_AUTOHSCROLL as u32 | ES_NUMBER as u32,
        334,
        36,
        114,
        24,
        ID_EDIT_SIZE,
        font_ui,
    );
    let list_sizes = create_ctrl(
        WS_EX_CLIENTEDGE,
        "LISTBOX",
        "",
        WS_VSCROLL | WS_TABSTOP | LBS_NOTIFY as u32,
        334,
        66,
        114,
        142,
        ID_LIST_SIZES,
        font_ui,
    );

    let chk_all = create_ctrl(
        0,
        "BUTTON",
        tr.font_chk_all,
        WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        16,
        214,
        430,
        22,
        ID_CHK_ALL_FONTS,
        font_ui,
    );

    create_ctrl(0, "STATIC", tr.font_lbl_preview, 0, 16, 244, 200, 20, 0, font_bold);

    create_ctrl(0, "BUTTON", tr.font_btn_reset, WS_TABSTOP | BS_PUSHBUTTON as u32, 16, 352, 94, 30, ID_BTN_RESET, font_ui);
    create_ctrl(0, "BUTTON", tr.font_btn_ok, WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 260, 352, 92, 30, ID_BTN_OK, font_bold);
    create_ctrl(0, "BUTTON", tr.dlg_btn_cancel, WS_TABSTOP | BS_PUSHBUTTON as u32, 358, 352, 90, 30, ID_BTN_CANCEL, font_ui);

    // Populate preset sizes
    for (idx, &sz) in PRESET_SIZES.iter().enumerate() {
        let w = to_wide(&sz.to_string());
        unsafe {
            SendMessageW(list_sizes, LB_ADDSTRING, 0, w.as_ptr() as LPARAM);
            if sz == current_size {
                SendMessageW(list_sizes, LB_SETCURSEL, idx, 0);
            }
        }
    }

    let (mono_fonts, all_fonts) = enumerate_system_fonts(hwnd);
    let show_all = !mono_fonts.iter().any(|f| f.eq_ignore_ascii_case(current_font))
        && all_fonts.iter().any(|f| f.eq_ignore_ascii_case(current_font));
    if show_all {
        unsafe { SendMessageW(chk_all, BM_SETCHECK, BST_CHECKED as WPARAM, 0) };
    }

    let preview_rect = RECT {
        left: s(16),
        top: s(266),
        right: s(448),
        bottom: s(340),
    };

    let mut state = Box::new(FontDialogState {
        hwnd,
        dpi,
        selected_name: current_font.to_string(),
        selected_size: current_size.clamp(7, 36),
        mono_fonts,
        all_fonts,
        show_all,
        preview_rect,
        preview_font: null_mut(),
        updating_size: false,
        result: None,
        done: false,
        list_fonts,
        list_sizes,
        edit_size,
        chk_all,
    });

    state.populate_font_list();
    state.rebuild_preview_font();

    let state_ptr = &mut *state as *mut FontDialogState;
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        EnableWindow(owner, 0);
        ShowWindow(hwnd, SW_SHOW);
        SetFocus(list_fonts);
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
        if !state.preview_font.is_null() {
            DeleteObject(state.preview_font as _);
        }
        DeleteObject(font_ui as _);
        DeleteObject(font_bold as _);
    }

    state.result
}

impl FontDialogState {
    fn populate_font_list(&mut self) {
        unsafe { SendMessageW(self.list_fonts, LB_RESETCONTENT, 0, 0) };
        let source = if self.show_all {
            &self.all_fonts
        } else {
            &self.mono_fonts
        };
        let mut sel_idx: Option<usize> = None;
        for (i, name) in source.iter().enumerate() {
            let w = to_wide(name);
            unsafe { SendMessageW(self.list_fonts, LB_ADDSTRING, 0, w.as_ptr() as LPARAM) };
            if name.eq_ignore_ascii_case(&self.selected_name) {
                sel_idx = Some(i);
            }
        }
        if let Some(i) = sel_idx {
            unsafe { SendMessageW(self.list_fonts, LB_SETCURSEL, i, 0) };
        } else if !source.is_empty() {
            unsafe { SendMessageW(self.list_fonts, LB_SETCURSEL, 0, 0) };
            self.selected_name = source[0].clone();
        }
    }

    fn rebuild_preview_font(&mut self) {
        unsafe {
            if !self.preview_font.is_null() {
                DeleteObject(self.preview_font as _);
            }
            let px = -((self.selected_size * self.dpi as i32 + 36) / 72);
            let face = to_wide(&self.selected_name);
            self.preview_font = CreateFontW(
                px,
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
            InvalidateRect(self.hwnd, &self.preview_rect, 0);
        }
    }

    fn sync_size_list(&self) {
        if let Some(idx) = PRESET_SIZES.iter().position(|&s| s == self.selected_size) {
            unsafe { SendMessageW(self.list_sizes, LB_SETCURSEL, idx, 0) };
        } else {
            unsafe { SendMessageW(self.list_sizes, LB_SETCURSEL, usize::MAX, 0) };
        }
    }

    fn confirm(&mut self) {
        self.result = Some(FontDialogResult {
            font_name: self.selected_name.clone(),
            font_size: self.selected_size.clamp(7, 36),
        });
        self.done = true;
    }

    fn paint_preview(&self) {
        let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
        let hdc = unsafe { BeginPaint(self.hwnd, &mut ps) };
        if hdc.is_null() {
            return;
        }
        unsafe {
            let br = CreateSolidBrush(theme::TERM_BG);
            FillRect(hdc, &self.preview_rect, br);
            DeleteObject(br as _);

            let old_font = SelectObject(hdc, self.preview_font as _);
            SetBkMode(hdc, TRANSPARENT as i32);
            SetBkColor(hdc, theme::TERM_BG);
            SetTextColor(hdc, theme::TERM_FG);

            let pad = scale_dpi(8, self.dpi);
            let mut r = RECT {
                left: self.preview_rect.left + pad,
                top: self.preview_rect.top + pad,
                right: self.preview_rect.right - pad,
                bottom: self.preview_rect.bottom - pad,
            };
            let sample = format!(
                "user@linux:~$ ls -la  ({} {}pt)\r\nAaBbCc 0123456789 한글 日本語 中文 []{{}}() -> !=",
                self.selected_name, self.selected_size
            );
            let wide = to_wide(&sample);
            DrawTextW(hdc, wide.as_ptr(), (wide.len() as i32) - 1, &mut r, DT_LEFT | DT_NOPREFIX);
            SelectObject(hdc, old_font);
            EndPaint(self.hwnd, &ps);
        }
    }
}

fn read_listbox_selected(lb: HWND) -> Option<String> {
    unsafe {
        let idx = SendMessageW(lb, LB_GETCURSEL, 0, 0);
        if idx < 0 {
            return None;
        }
        let len = SendMessageW(lb, LB_GETTEXTLEN, idx as WPARAM, 0);
        if len <= 0 {
            return None;
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        SendMessageW(lb, LB_GETTEXT, idx as WPARAM, buf.as_mut_ptr() as LPARAM);
        Some(from_wide_slice(&buf))
    }
}

fn read_edit_text(edit: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(edit);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32);
        from_wide_slice(&buf)
    }
}

unsafe extern "system" fn font_dialog_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut FontDialogState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *ptr;

    match msg {
        WM_PAINT => {
            st.paint_preview();
            return 0;
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            match id {
                ID_LIST_FONTS => {
                    if let Some(name) = read_listbox_selected(st.list_fonts) {
                        st.selected_name = name;
                        st.rebuild_preview_font();
                        if code == LBN_DBLCLK {
                            st.confirm();
                        }
                    }
                }
                ID_LIST_SIZES if code == LBN_SELCHANGE || code == LBN_DBLCLK => {
                    if let Some(s) = read_listbox_selected(st.list_sizes) {
                        if let Ok(sz) = s.parse::<i32>() {
                            st.selected_size = sz.clamp(7, 36);
                            st.updating_size = true;
                            let w = to_wide(&st.selected_size.to_string());
                            SetWindowTextW(st.edit_size, w.as_ptr());
                            st.updating_size = false;
                            st.rebuild_preview_font();
                            if code == LBN_DBLCLK {
                                st.confirm();
                            }
                        }
                    }
                }
                ID_EDIT_SIZE if code == EN_CHANGE && !st.updating_size => {
                    if let Ok(sz) = read_edit_text(st.edit_size).trim().parse::<i32>() {
                        if (7..=36).contains(&sz) {
                            st.selected_size = sz;
                            st.sync_size_list();
                            st.rebuild_preview_font();
                        }
                    }
                }
                ID_CHK_ALL_FONTS => {
                    let checked = SendMessageW(st.chk_all, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
                    st.show_all = checked;
                    st.populate_font_list();
                    st.rebuild_preview_font();
                }
                ID_BTN_RESET => {
                    st.selected_name = "Cascadia Mono".to_string();
                    st.selected_size = 11;
                    st.show_all = false;
                    SendMessageW(st.chk_all, BM_SETCHECK, BST_UNCHECKED as WPARAM, 0);
                    st.updating_size = true;
                    let w = to_wide("11");
                    SetWindowTextW(st.edit_size, w.as_ptr());
                    st.updating_size = false;
                    st.populate_font_list();
                    st.sync_size_list();
                    st.rebuild_preview_font();
                }
                ID_BTN_OK | 1 => {
                    st.confirm();
                }
                ID_BTN_CANCEL | 2 => {
                    st.result = None;
                    st.done = true;
                }
                _ => {}
            }
            return 0;
        }
        WM_CLOSE | WM_DESTROY => {
            st.result = None;
            st.done = true;
            return 0;
        }
        _ => {}
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}
