use std::collections::VecDeque;
use unicode_width::UnicodeWidthChar;
use vte::{Params, Parser, Perform};

pub const FLAG_BOLD: u8 = 1 << 0;
pub const FLAG_DIM: u8 = 1 << 1;
pub const FLAG_ITALIC: u8 = 1 << 2;
pub const FLAG_UNDERLINE: u8 = 1 << 3;
pub const FLAG_INVERSE: u8 = 1 << 4;
pub const FLAG_HIDDEN: u8 = 1 << 5;
pub const FLAG_STRIKE: u8 = 1 << 6;
pub const FLAG_WIDE_CONT: u8 = 1 << 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    DefaultFg,
    DefaultBg,
    Indexed(u8),
    Rgb(u8, u8, u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: Color,
    pub bg: Color,
    pub flags: u8,
    pub width: u8,
}

impl Cell {
    pub const fn blank() -> Self {
        Self {
            ch: ' ',
            fg: Color::DefaultFg,
            bg: Color::DefaultBg,
            flags: 0,
            width: 1,
        }
    }

    pub fn blank_with_bg(bg: Color) -> Self {
        Self {
            ch: ' ',
            fg: Color::DefaultFg,
            bg,
            flags: 0,
            width: 1,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Line {
    pub cells: Vec<Cell>,
    pub wrapped: bool,
}

impl Line {
    pub fn new(cols: usize, bg: Color) -> Self {
        Self {
            cells: vec![Cell::blank_with_bg(bg); cols],
            wrapped: false,
        }
    }

    #[inline]
    pub fn clear_with(&mut self, cols: usize, bg: Color) {
        let blank = Cell::blank_with_bg(bg);
        if self.cells.len() == cols {
            self.cells.fill(blank);
        } else {
            self.cells.clear();
            self.cells.resize(cols, blank);
        }
        self.wrapped = false;
    }

    pub fn resize(&mut self, cols: usize, bg: Color) {
        self.cells.resize(cols, Cell::blank_with_bg(bg));
    }
}

#[derive(Debug, Clone)]
struct SavedScreen {
    grid: Vec<Line>,
    cursor_row: usize,
    cursor_col: usize,
    pending_wrap: bool,
    scroll_top: usize,
    scroll_bottom: usize,
    pen: Cell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pos {
    /// Absolute row index (0 = oldest scrollback line, scrollback.len() = top visible row)
    pub row: usize,
    pub col: usize,
}

pub struct Terminal {
    parser: Parser,
    state: TerminalState,
}

pub struct TerminalState {
    pub cols: usize,
    pub rows: usize,
    pub grid: Vec<Line>,
    pub scrollback: VecDeque<Line>,
    pub max_scrollback: usize,
    alt_saved: Option<SavedScreen>,
    pub cursor_row: usize,
    pub cursor_col: usize,
    pub cursor_visible: bool,
    pending_wrap: bool,
    saved_cursor: (usize, usize, Cell),
    scroll_top: usize,
    scroll_bottom: usize,
    pen: Cell,
    pub title: String,
    pub title_dirty: bool,
    pub app_cursor_keys: bool,
    pub bracketed_paste: bool,
    pub auto_wrap: bool,
    pub origin_mode: bool,
    pub insert_mode: bool,
    pub mouse_tracking: bool,
    pub sgr_mouse: bool,
    pub bell_count: u64,
    pub dirty: bool,
    pub full_redraw: bool,
    pub dirty_rows: Vec<bool>,
    tab_stops: Vec<bool>,
    responses: Vec<Vec<u8>>,
}

impl Terminal {
    pub fn new(cols: usize, rows: usize, max_scrollback: usize) -> Self {
        Self {
            parser: Parser::new(),
            state: TerminalState::new(cols, rows, max_scrollback),
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        self.parser.advance(&mut self.state, bytes);
        self.state.dirty = true;
        std::mem::take(&mut self.state.responses)
    }

    pub fn state(&self) -> &TerminalState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut TerminalState {
        &mut self.state
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        self.state.resize(cols, rows);
    }

    pub fn clear_scrollback(&mut self) {
        self.state.scrollback.clear();
        self.state.dirty = true;
    }

    pub fn reset(&mut self) {
        let cols = self.state.cols;
        let rows = self.state.rows;
        let sb = self.state.max_scrollback;
        self.parser = Parser::new();
        self.state = TerminalState::new(cols, rows, sb);
    }

    pub fn write_local_message(&mut self, msg: &str) {
        let _ = self.feed(msg.as_bytes());
    }
}

impl TerminalState {
    pub fn new(cols: usize, rows: usize, max_scrollback: usize) -> Self {
        let cols = cols.max(2);
        let rows = rows.max(1);
        let grid = (0..rows).map(|_| Line::new(cols, Color::DefaultBg)).collect();
        let tab_stops = default_tab_stops(cols);
        Self {
            cols,
            rows,
            grid,
            scrollback: VecDeque::new(),
            max_scrollback,
            alt_saved: None,
            cursor_row: 0,
            cursor_col: 0,
            cursor_visible: true,
            pending_wrap: false,
            saved_cursor: (0, 0, Cell::blank()),
            scroll_top: 0,
            scroll_bottom: rows - 1,
            pen: Cell::blank(),
            title: String::new(),
            title_dirty: false,
            app_cursor_keys: false,
            bracketed_paste: false,
            auto_wrap: true,
            origin_mode: false,
            insert_mode: false,
            mouse_tracking: false,
            sgr_mouse: false,
            bell_count: 0,
            dirty: true,
            full_redraw: true,
            dirty_rows: vec![true; rows],
            tab_stops,
            responses: Vec::new(),
        }
    }

    #[inline]
    pub fn clear_dirty(&mut self) {
        self.dirty = false;
        self.full_redraw = false;
        self.dirty_rows.fill(false);
    }

    pub fn is_alt_screen(&self) -> bool {
        self.alt_saved.is_some()
    }

    pub fn total_lines(&self) -> usize {
        if self.is_alt_screen() {
            self.rows
        } else {
            self.scrollback.len() + self.rows
        }
    }

    pub fn scrollback_len(&self) -> usize {
        if self.is_alt_screen() {
            0
        } else {
            self.scrollback.len()
        }
    }

    /// Returns a line at absolute index (0..total_lines()).
    pub fn line_at(&self, abs_row: usize) -> Option<&Line> {
        if self.is_alt_screen() {
            self.grid.get(abs_row)
        } else if abs_row < self.scrollback.len() {
            self.scrollback.get(abs_row)
        } else {
            self.grid.get(abs_row - self.scrollback.len())
        }
    }

    /// Extract selected text from start..=end (order-independent).
    pub fn extract_text(&self, a: Pos, b: Pos) -> String {
        let (start, end) = if (a.row, a.col) <= (b.row, b.col) {
            (a, b)
        } else {
            (b, a)
        };
        let mut out = String::new();
        for row in start.row..=end.row {
            let Some(line) = self.line_at(row) else {
                continue;
            };
            let c0 = if row == start.row { start.col } else { 0 };
            let c1 = if row == end.row {
                end.col.min(line.cells.len().saturating_sub(1))
            } else {
                line.cells.len().saturating_sub(1)
            };
            if c0 <= c1 && c0 < line.cells.len() {
                let mut line_str = String::new();
                for col in c0..=c1 {
                    let cell = line.cells[col];
                    if (cell.flags & FLAG_WIDE_CONT) != 0 {
                        continue;
                    }
                    line_str.push(cell.ch);
                }
                if row < end.row {
                    let trimmed = line_str.trim_end_matches(' ');
                    out.push_str(trimmed);
                    if !line.wrapped {
                        out.push_str("\r\n");
                    }
                } else {
                    out.push_str(line_str.trim_end_matches(' '));
                }
            } else if row < end.row && !line.wrapped {
                out.push_str("\r\n");
            }
        }
        out
    }

    pub fn resize(&mut self, new_cols: usize, new_rows: usize) {
        let new_cols = new_cols.max(2);
        let new_rows = new_rows.max(1);
        if new_cols == self.cols && new_rows == self.rows {
            return;
        }

        for line in &mut self.grid {
            line.resize(new_cols, Color::DefaultBg);
        }

        if new_rows > self.rows {
            let extra = new_rows - self.rows;
            // Pull lines back from scrollback if on primary screen
            if !self.is_alt_screen() {
                let mut pulled = 0;
                while pulled < extra {
                    if let Some(mut line) = self.scrollback.pop_back() {
                        line.resize(new_cols, Color::DefaultBg);
                        self.grid.insert(0, line);
                        self.cursor_row += 1;
                        pulled += 1;
                    } else {
                        break;
                    }
                }
            }
            while self.grid.len() < new_rows {
                self.grid.push(Line::new(new_cols, Color::DefaultBg));
            }
        } else if new_rows < self.rows {
            let remove = self.rows - new_rows;
            for _ in 0..remove {
                // Prefer trimming empty bottom lines below cursor before pushing to scrollback
                if self.grid.len() - 1 > self.cursor_row {
                    self.grid.pop();
                } else {
                    let top = self.grid.remove(0);
                    if !self.is_alt_screen() {
                        self.push_scrollback(top);
                    }
                    self.cursor_row = self.cursor_row.saturating_sub(1);
                }
            }
        }

        self.cols = new_cols;
        self.rows = new_rows;
        self.cursor_row = self.cursor_row.min(self.rows - 1);
        self.cursor_col = self.cursor_col.min(self.cols - 1);
        self.pending_wrap = false;
        self.scroll_top = 0;
        self.scroll_bottom = self.rows - 1;
        self.tab_stops = default_tab_stops(self.cols);
        self.dirty_rows.resize(self.rows, true);
        self.dirty_rows.fill(true);
        self.full_redraw = true;
        self.dirty = true;
    }

    /// Pushes `line` into scrollback and returns a recycled Line buffer (if scrollback was full)
    /// to eliminate heap allocations during sustained high-speed scrolling.
    #[inline]
    fn push_scrollback_recycle(&mut self, line: Line) -> Option<Line> {
        if self.max_scrollback == 0 {
            return Some(line);
        }
        let recycled = if self.scrollback.len() >= self.max_scrollback {
            self.scrollback.pop_front()
        } else {
            None
        };
        self.scrollback.push_back(line);
        recycled
    }

    fn push_scrollback(&mut self, line: Line) {
        let _ = self.push_scrollback_recycle(line);
    }

    fn scroll_up(&mut self, count: usize) {
        let top = self.scroll_top.min(self.rows - 1);
        let bottom = self.scroll_bottom.min(self.rows - 1);
        if top > bottom {
            return;
        }
        let region_len = bottom - top + 1;
        let count = count.min(region_len);
        let bg = self.pen.bg;
        let save_sb = top == 0 && bottom == self.rows - 1 && !self.is_alt_screen();

        if !save_sb {
            // Zero-allocation in-place slice rotation for scroll regions & alt screen
            self.grid[top..=bottom].rotate_left(count);
            for r in (bottom + 1 - count)..=bottom {
                self.grid[r].clear_with(self.cols, bg);
            }
        } else {
            // Zero-allocation recycling once scrollback reaches capacity
            for _ in 0..count {
                self.grid.rotate_left(1);
                let evicted = std::mem::replace(
                    &mut self.grid[bottom],
                    Line {
                        cells: Vec::new(),
                        wrapped: false,
                    },
                );
                let mut recycled = self
                    .push_scrollback_recycle(evicted)
                    .unwrap_or_else(|| Line::new(self.cols, bg));
                recycled.clear_with(self.cols, bg);
                self.grid[bottom] = recycled;
            }
        }
        self.full_redraw = true;
    }

    fn scroll_down(&mut self, count: usize) {
        let top = self.scroll_top.min(self.rows - 1);
        let bottom = self.scroll_bottom.min(self.rows - 1);
        if top > bottom {
            return;
        }
        let region_len = bottom - top + 1;
        let count = count.min(region_len);
        let bg = self.pen.bg;
        // Zero-allocation in-place rotation
        self.grid[top..=bottom].rotate_right(count);
        for r in top..(top + count) {
            self.grid[r].clear_with(self.cols, bg);
        }
        self.full_redraw = true;
    }

    fn line_feed(&mut self) {
        self.pending_wrap = false;
        if self.cursor_row == self.scroll_bottom {
            self.scroll_up(1);
        } else if self.cursor_row + 1 < self.rows {
            self.cursor_row += 1;
        }
    }

    fn reverse_index(&mut self) {
        self.pending_wrap = false;
        if self.cursor_row == self.scroll_top {
            self.scroll_down(1);
        } else if self.cursor_row > 0 {
            self.cursor_row -= 1;
        }
    }

    fn clear_cell_overlap(&mut self, row: usize, col: usize) {
        if row >= self.rows || col >= self.cols {
            return;
        }
        let cell = self.grid[row].cells[col];
        if (cell.flags & FLAG_WIDE_CONT) != 0 && col > 0 {
            self.grid[row].cells[col - 1] = Cell::blank_with_bg(self.pen.bg);
            self.grid[row].cells[col] = Cell::blank_with_bg(self.pen.bg);
        } else if cell.width == 2 && col + 1 < self.cols {
            self.grid[row].cells[col] = Cell::blank_with_bg(self.pen.bg);
            self.grid[row].cells[col + 1] = Cell::blank_with_bg(self.pen.bg);
        }
    }

    #[inline(always)]
    fn put_char(&mut self, c: char) {
        // Ultra-fast ASCII path (95%+ of Linux terminal output): skips UnicodeWidthChar & overlap checks
        if c.is_ascii() && !self.insert_mode && !self.pending_wrap {
            let row = self.cursor_row;
            let col = self.cursor_col;
            let existing = self.grid[row].cells[col];
            if existing.width == 1 && (existing.flags & FLAG_WIDE_CONT) == 0 {
                let mut cell = self.pen;
                cell.ch = c;
                cell.width = 1;
                cell.flags &= !FLAG_WIDE_CONT;
                self.grid[row].cells[col] = cell;
                self.dirty_rows[row] = true;
                if col + 1 >= self.cols {
                    self.cursor_col = self.cols - 1;
                    self.pending_wrap = true;
                } else {
                    self.cursor_col = col + 1;
                }
                return;
            }
        }

        let width = if c.is_ascii() {
            1
        } else {
            UnicodeWidthChar::width(c).unwrap_or(1)
        };
        if width == 0 {
            return;
        }

        if self.pending_wrap {
            if self.auto_wrap {
                self.grid[self.cursor_row].wrapped = true;
                self.cursor_col = 0;
                self.line_feed();
            } else {
                self.pending_wrap = false;
            }
        }

        if width == 2 && self.cursor_col + 1 >= self.cols {
            if self.auto_wrap {
                self.grid[self.cursor_row].cells[self.cursor_col] =
                    Cell::blank_with_bg(self.pen.bg);
                self.grid[self.cursor_row].wrapped = true;
                self.dirty_rows[self.cursor_row] = true;
                self.cursor_col = 0;
                self.line_feed();
            } else {
                return;
            }
        }

        if self.insert_mode {
            self.insert_chars(width);
        }

        self.clear_cell_overlap(self.cursor_row, self.cursor_col);
        if width == 2 && self.cursor_col + 1 < self.cols {
            self.clear_cell_overlap(self.cursor_row, self.cursor_col + 1);
        }

        let mut cell = self.pen;
        cell.ch = c;
        cell.width = width as u8;
        cell.flags &= !FLAG_WIDE_CONT;
        self.grid[self.cursor_row].cells[self.cursor_col] = cell;

        if width == 2 && self.cursor_col + 1 < self.cols {
            let mut cont = self.pen;
            cont.ch = ' ';
            cont.width = 0;
            cont.flags |= FLAG_WIDE_CONT;
            self.grid[self.cursor_row].cells[self.cursor_col + 1] = cont;
        }
        self.dirty_rows[self.cursor_row] = true;

        if self.cursor_col + width >= self.cols {
            self.cursor_col = self.cols - 1;
            self.pending_wrap = true;
        } else {
            self.cursor_col += width;
        }
    }

    fn insert_chars(&mut self, n: usize) {
        let row = self.cursor_row;
        let col = self.cursor_col;
        let n = n.min(self.cols - col);
        let bg = self.pen.bg;
        let cells = &mut self.grid[row].cells;
        for i in (col + n..self.cols).rev() {
            cells[i] = cells[i - n];
        }
        for i in col..col + n {
            cells[i] = Cell::blank_with_bg(bg);
        }
        self.dirty_rows[row] = true;
    }

    fn delete_chars(&mut self, n: usize) {
        let row = self.cursor_row;
        let col = self.cursor_col;
        let n = n.min(self.cols - col);
        let bg = self.pen.bg;
        let cells = &mut self.grid[row].cells;
        for i in col..self.cols - n {
            cells[i] = cells[i + n];
        }
        for i in self.cols - n..self.cols {
            cells[i] = Cell::blank_with_bg(bg);
        }
        self.dirty_rows[row] = true;
    }

    fn insert_lines(&mut self, n: usize) {
        if self.cursor_row < self.scroll_top || self.cursor_row > self.scroll_bottom {
            return;
        }
        let max_n = self.scroll_bottom - self.cursor_row + 1;
        let n = n.min(max_n);
        let bg = self.pen.bg;
        let row = self.cursor_row;
        self.grid[row..=self.scroll_bottom].rotate_right(n);
        for r in row..(row + n) {
            self.grid[r].clear_with(self.cols, bg);
        }
        self.full_redraw = true;
    }

    fn delete_lines(&mut self, n: usize) {
        if self.cursor_row < self.scroll_top || self.cursor_row > self.scroll_bottom {
            return;
        }
        let max_n = self.scroll_bottom - self.cursor_row + 1;
        let n = n.min(max_n);
        let bg = self.pen.bg;
        let row = self.cursor_row;
        self.grid[row..=self.scroll_bottom].rotate_left(n);
        for r in (self.scroll_bottom + 1 - n)..=self.scroll_bottom {
            self.grid[r].clear_with(self.cols, bg);
        }
        self.full_redraw = true;
    }

    fn erase_in_display(&mut self, mode: u16) {
        let bg = self.pen.bg;
        match mode {
            0 => {
                // Cursor to end
                let blank = Cell::blank_with_bg(bg);
                self.grid[self.cursor_row].cells[self.cursor_col..self.cols].fill(blank);
                for r in self.cursor_row + 1..self.rows {
                    self.grid[r].clear_with(self.cols, bg);
                }
            }
            1 => {
                // Start to cursor
                for r in 0..self.cursor_row {
                    self.grid[r].clear_with(self.cols, bg);
                }
                let end = self.cursor_col.min(self.cols - 1);
                self.grid[self.cursor_row].cells[0..=end].fill(Cell::blank_with_bg(bg));
            }
            2 => {
                // Entire screen
                for r in 0..self.rows {
                    self.grid[r].clear_with(self.cols, bg);
                }
            }
            3 => {
                // Entire screen + scrollback
                for r in 0..self.rows {
                    self.grid[r].clear_with(self.cols, bg);
                }
                self.scrollback.clear();
            }
            _ => {}
        }
        self.full_redraw = true;
    }

    fn erase_in_line(&mut self, mode: u16) {
        let bg = self.pen.bg;
        let row = self.cursor_row;
        match mode {
            0 => {
                self.grid[row].cells[self.cursor_col..self.cols].fill(Cell::blank_with_bg(bg));
            }
            1 => {
                let end = self.cursor_col.min(self.cols - 1);
                self.grid[row].cells[0..=end].fill(Cell::blank_with_bg(bg));
            }
            2 => {
                self.grid[row].clear_with(self.cols, bg);
            }
            _ => {}
        }
        self.dirty_rows[row] = true;
    }

    fn enter_alt_screen(&mut self, save_cursor: bool) {
        if self.alt_saved.is_some() {
            return;
        }
        if save_cursor {
            self.saved_cursor = (self.cursor_row, self.cursor_col, self.pen);
        }
        let saved = SavedScreen {
            grid: std::mem::replace(
                &mut self.grid,
                (0..self.rows)
                    .map(|_| Line::new(self.cols, Color::DefaultBg))
                    .collect(),
            ),
            cursor_row: self.cursor_row,
            cursor_col: self.cursor_col,
            pending_wrap: self.pending_wrap,
            scroll_top: self.scroll_top,
            scroll_bottom: self.scroll_bottom,
            pen: self.pen,
        };
        self.alt_saved = Some(saved);
        self.cursor_row = 0;
        self.cursor_col = 0;
        self.pending_wrap = false;
        self.scroll_top = 0;
        self.scroll_bottom = self.rows - 1;
        self.full_redraw = true;
    }

    fn leave_alt_screen(&mut self, restore_cursor: bool) {
        let Some(mut saved) = self.alt_saved.take() else {
            return;
        };
        // Adjust saved grid if terminal was resized while in alt screen
        for line in &mut saved.grid {
            line.resize(self.cols, Color::DefaultBg);
        }
        saved
            .grid
            .resize_with(self.rows, || Line::new(self.cols, Color::DefaultBg));
        self.grid = saved.grid;
        self.scroll_top = saved.scroll_top.min(self.rows.saturating_sub(1));
        self.scroll_bottom = saved.scroll_bottom.min(self.rows.saturating_sub(1));
        if self.scroll_top > self.scroll_bottom {
            self.scroll_top = 0;
            self.scroll_bottom = self.rows.saturating_sub(1);
        }
        if restore_cursor {
            self.cursor_row = self.saved_cursor.0.min(self.rows - 1);
            self.cursor_col = self.saved_cursor.1.min(self.cols - 1);
            self.pen = self.saved_cursor.2;
            self.pending_wrap = false;
        } else {
            self.cursor_row = saved.cursor_row.min(self.rows - 1);
            self.cursor_col = saved.cursor_col.min(self.cols - 1);
            self.pen = saved.pen;
            self.pending_wrap = saved.pending_wrap;
        }
        self.full_redraw = true;
    }

    fn handle_sgr(&mut self, params: &Params) {
        if params.is_empty() {
            self.pen = Cell::blank();
            return;
        }
        let mut iter = params.iter();
        while let Some(slice) = iter.next() {
            let p = slice.first().copied().unwrap_or(0);
            match p {
                0 => self.pen = Cell::blank(),
                1 => self.pen.flags |= FLAG_BOLD,
                2 => self.pen.flags |= FLAG_DIM,
                3 => self.pen.flags |= FLAG_ITALIC,
                4 => self.pen.flags |= FLAG_UNDERLINE,
                7 => self.pen.flags |= FLAG_INVERSE,
                8 => self.pen.flags |= FLAG_HIDDEN,
                9 => self.pen.flags |= FLAG_STRIKE,
                21 | 22 => self.pen.flags &= !(FLAG_BOLD | FLAG_DIM),
                23 => self.pen.flags &= !FLAG_ITALIC,
                24 => self.pen.flags &= !FLAG_UNDERLINE,
                27 => self.pen.flags &= !FLAG_INVERSE,
                28 => self.pen.flags &= !FLAG_HIDDEN,
                29 => self.pen.flags &= !FLAG_STRIKE,
                30..=37 => self.pen.fg = Color::Indexed((p - 30) as u8),
                38 => {
                    if let Some(c) = parse_extended_color(slice, &mut iter) {
                        self.pen.fg = c;
                    }
                }
                39 => self.pen.fg = Color::DefaultFg,
                40..=47 => self.pen.bg = Color::Indexed((p - 40) as u8),
                48 => {
                    if let Some(c) = parse_extended_color(slice, &mut iter) {
                        self.pen.bg = c;
                    }
                }
                49 => self.pen.bg = Color::DefaultBg,
                90..=97 => self.pen.fg = Color::Indexed((p - 90 + 8) as u8),
                100..=107 => self.pen.bg = Color::Indexed((p - 100 + 8) as u8),
                _ => {}
            }
        }
    }

    fn set_private_mode(&mut self, mode: u16, enable: bool) {
        match mode {
            1 => self.app_cursor_keys = enable,
            6 => {
                self.origin_mode = enable;
                self.cursor_row = if enable { self.scroll_top } else { 0 };
                self.cursor_col = 0;
                self.pending_wrap = false;
            }
            7 => self.auto_wrap = enable,
            25 => self.cursor_visible = enable,
            47 | 1047 => {
                if enable {
                    self.enter_alt_screen(false);
                } else {
                    self.leave_alt_screen(false);
                }
            }
            1048 => {
                if enable {
                    self.saved_cursor = (self.cursor_row, self.cursor_col, self.pen);
                } else {
                    self.cursor_row = self.saved_cursor.0.min(self.rows - 1);
                    self.cursor_col = self.saved_cursor.1.min(self.cols - 1);
                    self.pen = self.saved_cursor.2;
                    self.pending_wrap = false;
                }
            }
            1049 => {
                if enable {
                    self.enter_alt_screen(true);
                } else {
                    self.leave_alt_screen(true);
                }
            }
            1000 | 1002 | 1003 => self.mouse_tracking = enable,
            1006 => self.sgr_mouse = enable,
            2004 => self.bracketed_paste = enable,
            _ => {}
        }
    }
}

fn parse_extended_color<'a>(
    current_slice: &[u16],
    iter: &mut vte::ParamsIter<'a>,
) -> Option<Color> {
    // Handles both colon-separated (38:2:r:g:b / 38:5:n) and semicolon-separated (38;2;r;g;b / 38;5;n)
    if current_slice.len() >= 3 {
        match current_slice[1] {
            5 => return Some(Color::Indexed(current_slice[2] as u8)),
            2 if current_slice.len() >= 5 => {
                let offset = if current_slice.len() >= 6 { 3 } else { 2 };
                return Some(Color::Rgb(
                    current_slice[offset] as u8,
                    current_slice[offset + 1] as u8,
                    current_slice[offset + 2] as u8,
                ));
            }
            _ => {}
        }
    }
    let kind = iter.next()?.first().copied()?;
    match kind {
        5 => {
            let idx = iter.next()?.first().copied()? as u8;
            Some(Color::Indexed(idx))
        }
        2 => {
            let r = iter.next()?.first().copied()? as u8;
            let g = iter.next()?.first().copied()? as u8;
            let b = iter.next()?.first().copied()? as u8;
            Some(Color::Rgb(r, g, b))
        }
        _ => None,
    }
}

fn param_or(params: &Params, idx: usize, default: u16) -> u16 {
    params
        .iter()
        .nth(idx)
        .and_then(|s| s.first().copied())
        .map(|v| if v == 0 { default } else { v })
        .unwrap_or(default)
}

fn param_raw(params: &Params, idx: usize, default: u16) -> u16 {
    params
        .iter()
        .nth(idx)
        .and_then(|s| s.first().copied())
        .unwrap_or(default)
}

fn default_tab_stops(cols: usize) -> Vec<bool> {
    (0..cols).map(|i| i > 0 && i % 8 == 0).collect()
}

impl Perform for TerminalState {
    fn print(&mut self, c: char) {
        self.put_char(c);
    }

    fn execute(&mut self, byte: u8) {
        match byte {
            0x07 => self.bell_count += 1,
            0x08 => {
                // BS
                self.pending_wrap = false;
                if self.cursor_col > 0 {
                    self.cursor_col -= 1;
                }
            }
            0x09 => {
                // HT (Tab)
                self.pending_wrap = false;
                let mut next = self.cursor_col + 1;
                while next < self.cols && !self.tab_stops.get(next).copied().unwrap_or(false) {
                    next += 1;
                }
                self.cursor_col = next.min(self.cols - 1);
            }
            0x0A | 0x0B | 0x0C => {
                // LF, VT, FF
                self.line_feed();
            }
            0x0D => {
                // CR
                self.pending_wrap = false;
                self.cursor_col = 0;
            }
            _ => {}
        }
    }

    fn esc_dispatch(&mut self, intermediates: &[u8], _ignore: bool, byte: u8) {
        if !intermediates.is_empty() {
            return;
        }
        match byte {
            b'7' => self.saved_cursor = (self.cursor_row, self.cursor_col, self.pen),
            b'8' => {
                self.cursor_row = self.saved_cursor.0.min(self.rows - 1);
                self.cursor_col = self.saved_cursor.1.min(self.cols - 1);
                self.pen = self.saved_cursor.2;
                self.pending_wrap = false;
            }
            b'D' => self.line_feed(),
            b'E' => {
                self.cursor_col = 0;
                self.line_feed();
            }
            b'H' => {
                if self.cursor_col < self.tab_stops.len() {
                    self.tab_stops[self.cursor_col] = true;
                }
            }
            b'M' => self.reverse_index(),
            b'c' => {
                // RIS - Full Reset
                let cols = self.cols;
                let rows = self.rows;
                let sb = self.max_scrollback;
                *self = TerminalState::new(cols, rows, sb);
            }
            _ => {}
        }
    }

    fn osc_dispatch(&mut self, params: &[&[u8]], _bell_terminated: bool) {
        if params.len() >= 2 {
            let cmd = params[0];
            if cmd == b"0" || cmd == b"2" {
                if let Ok(title) = std::str::from_utf8(params[1]) {
                    self.title = title.to_string();
                    self.title_dirty = true;
                }
            }
        }
    }

    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], _ignore: bool, action: char) {
        let is_private = intermediates.first() == Some(&b'?');
        if is_private {
            match action {
                'h' => {
                    for p in params.iter() {
                        if let Some(&m) = p.first() {
                            self.set_private_mode(m, true);
                        }
                    }
                }
                'l' => {
                    for p in params.iter() {
                        if let Some(&m) = p.first() {
                            self.set_private_mode(m, false);
                        }
                    }
                }
                _ => {}
            }
            return;
        }

        if !intermediates.is_empty() {
            return;
        }

        match action {
            'A' => {
                // CUU - Cursor Up
                let n = param_or(params, 0, 1) as usize;
                let min_r = if self.cursor_row >= self.scroll_top {
                    self.scroll_top
                } else {
                    0
                };
                self.cursor_row = self.cursor_row.saturating_sub(n).max(min_r);
                self.pending_wrap = false;
            }
            'B' | 'e' => {
                // CUD - Cursor Down
                let n = param_or(params, 0, 1) as usize;
                let max_r = if self.cursor_row <= self.scroll_bottom {
                    self.scroll_bottom
                } else {
                    self.rows - 1
                };
                self.cursor_row = (self.cursor_row + n).min(max_r);
                self.pending_wrap = false;
            }
            'C' | 'a' => {
                // CUF - Cursor Forward
                let n = param_or(params, 0, 1) as usize;
                self.cursor_col = (self.cursor_col + n).min(self.cols - 1);
                self.pending_wrap = false;
            }
            'D' => {
                // CUB - Cursor Backward
                let n = param_or(params, 0, 1) as usize;
                self.cursor_col = self.cursor_col.saturating_sub(n);
                self.pending_wrap = false;
            }
            'E' => {
                // CNL
                let n = param_or(params, 0, 1) as usize;
                self.cursor_row = (self.cursor_row + n).min(self.rows - 1);
                self.cursor_col = 0;
                self.pending_wrap = false;
            }
            'F' => {
                // CPL
                let n = param_or(params, 0, 1) as usize;
                self.cursor_row = self.cursor_row.saturating_sub(n);
                self.cursor_col = 0;
                self.pending_wrap = false;
            }
            'G' | '`' => {
                // CHA - Cursor Horizontal Absolute
                let col = param_or(params, 0, 1) as usize;
                self.cursor_col = col.saturating_sub(1).min(self.cols - 1);
                self.pending_wrap = false;
            }
            'H' | 'f' => {
                // CUP - Cursor Position
                let row = param_or(params, 0, 1) as usize;
                let col = param_or(params, 1, 1) as usize;
                let base_row = if self.origin_mode { self.scroll_top } else { 0 };
                let max_row = if self.origin_mode {
                    self.scroll_bottom
                } else {
                    self.rows - 1
                };
                self.cursor_row = (base_row + row.saturating_sub(1)).min(max_row);
                self.cursor_col = col.saturating_sub(1).min(self.cols - 1);
                self.pending_wrap = false;
            }
            'd' => {
                // VPA - Vertical Position Absolute
                let row = param_or(params, 0, 1) as usize;
                self.cursor_row = row.saturating_sub(1).min(self.rows - 1);
                self.pending_wrap = false;
            }
            'J' => {
                let mode = param_raw(params, 0, 0);
                self.erase_in_display(mode);
            }
            'K' => {
                let mode = param_raw(params, 0, 0);
                self.erase_in_line(mode);
            }
            'X' => {
                // ECH - Erase Characters
                let n = param_or(params, 0, 1) as usize;
                let end = (self.cursor_col + n).min(self.cols);
                let bg = self.pen.bg;
                self.grid[self.cursor_row].cells[self.cursor_col..end]
                    .fill(Cell::blank_with_bg(bg));
                self.dirty_rows[self.cursor_row] = true;
            }
            'L' => {
                let n = param_or(params, 0, 1) as usize;
                self.insert_lines(n);
            }
            'M' => {
                let n = param_or(params, 0, 1) as usize;
                self.delete_lines(n);
            }
            '@' => {
                let n = param_or(params, 0, 1) as usize;
                self.insert_chars(n);
            }
            'P' => {
                let n = param_or(params, 0, 1) as usize;
                self.delete_chars(n);
            }
            'S' => {
                let n = param_or(params, 0, 1) as usize;
                self.scroll_up(n);
            }
            'T' => {
                let n = param_or(params, 0, 1) as usize;
                self.scroll_down(n);
            }
            'r' => {
                // DECSTBM - Set Scrolling Region
                let top = param_or(params, 0, 1) as usize;
                let bottom = param_or(params, 1, self.rows as u16) as usize;
                let t = top.saturating_sub(1).min(self.rows - 1);
                let b = bottom.saturating_sub(1).min(self.rows - 1);
                if t < b {
                    self.scroll_top = t;
                    self.scroll_bottom = b;
                    self.cursor_row = if self.origin_mode { t } else { 0 };
                    self.cursor_col = 0;
                    self.pending_wrap = false;
                }
            }
            'm' => self.handle_sgr(params),
            's' => self.saved_cursor = (self.cursor_row, self.cursor_col, self.pen),
            'u' => {
                self.cursor_row = self.saved_cursor.0.min(self.rows - 1);
                self.cursor_col = self.saved_cursor.1.min(self.cols - 1);
                self.pen = self.saved_cursor.2;
                self.pending_wrap = false;
            }
            'h' => {
                for p in params.iter() {
                    if p.first() == Some(&4) {
                        self.insert_mode = true;
                    }
                }
            }
            'l' => {
                for p in params.iter() {
                    if p.first() == Some(&4) {
                        self.insert_mode = false;
                    }
                }
            }
            'g' => {
                let mode = param_raw(params, 0, 0);
                if mode == 0 && self.cursor_col < self.tab_stops.len() {
                    self.tab_stops[self.cursor_col] = false;
                } else if mode == 3 {
                    self.tab_stops.fill(false);
                }
            }
            'n' => {
                // DSR - Device Status Report
                let mode = param_raw(params, 0, 0);
                match mode {
                    5 => self.responses.push(b"\x1b[0n".to_vec()),
                    6 => {
                        let resp = format!("\x1b[{};{}R", self.cursor_row + 1, self.cursor_col + 1);
                        self.responses.push(resp.into_bytes());
                    }
                    _ => {}
                }
            }
            'c' => {
                // Primary Device Attributes (VT220 / xterm)
                if param_raw(params, 0, 0) == 0 {
                    self.responses.push(b"\x1b[?62;c".to_vec());
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_text_and_colors() {
        let mut term = Terminal::new(80, 24, 100);
        term.feed("\x1b[1;31mHi\x1b[0m\r\n한글OK".as_bytes());
        let st = term.state();
        assert_eq!(st.grid[0].cells[0].ch, 'H');
        assert_eq!(st.grid[0].cells[0].fg, Color::Indexed(1));
        assert_ne!(st.grid[0].cells[0].flags & FLAG_BOLD, 0);
        assert_eq!(st.grid[1].cells[0].ch, '한');
        assert_eq!(st.grid[1].cells[0].width, 2);
        assert_ne!(st.grid[1].cells[1].flags & FLAG_WIDE_CONT, 0);
        assert_eq!(st.grid[1].cells[4].ch, 'O');
    }

    #[test]
    fn alt_screen_and_dsr() {
        let mut term = Terminal::new(80, 24, 100);
        term.feed(b"primary");
        term.feed(b"\x1b[?1049h\x1b[2;5Halt");
        assert!(term.state().is_alt_screen());
        assert_eq!(term.state().grid[1].cells[4].ch, 'a');
        let replies = term.feed(b"\x1b[6n");
        assert_eq!(replies, vec![b"\x1b[2;8R".to_vec()]);
        term.feed(b"\x1b[?1049l");
        assert!(!term.state().is_alt_screen());
        assert_eq!(term.state().grid[0].cells[0].ch, 'p');
    }

    #[test]
    fn selection_extraction() {
        let mut term = Terminal::new(20, 5, 50);
        term.feed("Hello World\r\n안녕 Rust".as_bytes());
        let text = term
            .state()
            .extract_text(Pos { row: 0, col: 0 }, Pos { row: 1, col: 9 });
        assert_eq!(text, "Hello World\r\n안녕 Rust");
    }

    #[test]
    fn high_throughput_scroll_and_ansi_perf() {
        let mut term = Terminal::new(120, 40, 5000);
        let chunk = "\x1b[32m2026-12-29 10:00:00\x1b[0m [INFO] worker-01 processed request id=982341 status=200 latency=1.2ms 한글\r\n";
        let mut payload = Vec::with_capacity(chunk.len() * 1000);
        for _ in 0..1000 {
            payload.extend_from_slice(chunk.as_bytes());
        }
        let start = std::time::Instant::now();
        for _ in 0..10 {
            term.feed(&payload);
        }
        let elapsed = start.elapsed();
        let total_bytes = payload.len() * 10;
        let mb_per_sec = (total_bytes as f64 / (1024.0 * 1024.0)) / elapsed.as_secs_f64().max(1e-6);
        eprintln!(
            "[BENCH] Terminal ANSI+UTF8+Scroll throughput: {:.1} MB/s ({} bytes in {:?})",
            mb_per_sec, total_bytes, elapsed
        );
        assert_eq!(term.state().scrollback_len(), 5000);
        assert!(mb_per_sec > 1.0, "unexpectedly slow throughput: {:.1} MB/s", mb_per_sec);
    }
}
