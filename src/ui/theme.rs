use crate::terminal::Color;

/// Win32 COLORREF is 0x00BBGGRR
#[inline]
pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

pub const TERM_BG: u32 = rgb(17, 19, 27);
pub const TERM_FG: u32 = rgb(224, 230, 240);
pub const CURSOR_BG: u32 = rgb(96, 165, 250);
pub const CURSOR_FG: u32 = rgb(17, 19, 27);
pub const SELECTION_BG: u32 = rgb(48, 84, 138);
pub const SELECTION_FG: u32 = rgb(245, 248, 255);

pub const BAR_BG: u32 = rgb(12, 14, 20);
pub const BAR_BORDER: u32 = rgb(36, 41, 56);
pub const TAB_ACTIVE_BG: u32 = rgb(28, 32, 46);
pub const TAB_ACTIVE_ACCENT: u32 = rgb(96, 165, 250);
pub const TAB_INACTIVE_BG: u32 = rgb(18, 21, 30);
pub const TAB_HOVER_BG: u32 = rgb(26, 30, 44);
pub const TAB_TEXT_ACTIVE: u32 = rgb(240, 244, 252);
pub const TAB_TEXT_INACTIVE: u32 = rgb(156, 166, 188);

pub const BTN_BG: u32 = rgb(24, 28, 40);
pub const BTN_HOVER_BG: u32 = rgb(38, 45, 64);
pub const BTN_REC_BG: u32 = rgb(120, 24, 42);
pub const BTN_TEXT: u32 = rgb(215, 224, 240);

pub const STATUS_BG: u32 = rgb(14, 16, 24);
pub const STATUS_TEXT: u32 = rgb(155, 166, 190);

pub const DOT_CONNECTED: u32 = rgb(34, 197, 94);
pub const DOT_CONNECTING: u32 = rgb(245, 158, 11);
pub const DOT_ERROR: u32 = rgb(239, 68, 68);
pub const DOT_DISCONNECTED: u32 = rgb(100, 110, 130);

pub const SCROLL_TRACK: u32 = rgb(20, 23, 33);
pub const SCROLL_THUMB: u32 = rgb(62, 70, 94);

/// High-contrast Tokyo-Night inspired ANSI 16 palette
const ANSI_16: [u32; 16] = [
    rgb(26, 29, 41),    // 0: Black
    rgb(247, 118, 142), // 1: Red
    rgb(158, 206, 106), // 2: Green
    rgb(224, 175, 104), // 3: Yellow
    rgb(122, 162, 247), // 4: Blue
    rgb(187, 154, 247), // 5: Magenta
    rgb(125, 207, 255), // 6: Cyan
    rgb(192, 202, 245), // 7: White
    rgb(86, 95, 137),   // 8: Bright Black
    rgb(255, 137, 157), // 9: Bright Red
    rgb(176, 224, 126), // 10: Bright Green
    rgb(242, 198, 132), // 11: Bright Yellow
    rgb(148, 184, 255), // 12: Bright Blue
    rgb(206, 178, 255), // 13: Bright Magenta
    rgb(158, 224, 255), // 14: Bright Cyan
    rgb(240, 244, 255), // 15: Bright White
];

#[inline]
pub fn resolve_color(color: Color, is_fg: bool, bold_bright: bool) -> u32 {
    match color {
        Color::DefaultFg => TERM_FG,
        Color::DefaultBg => TERM_BG,
        Color::Rgb(r, g, b) => rgb(r, g, b),
        Color::Indexed(mut idx) => {
            if is_fg && bold_bright && idx < 8 {
                idx += 8;
            }
            if idx < 16 {
                ANSI_16[idx as usize]
            } else if idx < 232 {
                let v = idx - 16;
                let r = v / 36;
                let g = (v % 36) / 6;
                let b = v % 6;
                let to_ch = |c: u8| if c == 0 { 0 } else { 55 + c * 40 };
                rgb(to_ch(r), to_ch(g), to_ch(b))
            } else {
                let gray = 8 + (idx - 232) * 10;
                rgb(gray, gray, gray)
            }
        }
    }
}

#[inline]
pub fn dim_color(colorref: u32) -> u32 {
    let r = ((colorref & 0xFF) * 2 / 3) as u8;
    let g = (((colorref >> 8) & 0xFF) * 2 / 3) as u8;
    let b = (((colorref >> 16) & 0xFF) * 2 / 3) as u8;
    rgb(r, g, b)
}
