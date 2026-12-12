//! Proper in-app container terminal.
//!
//! A real pseudo-terminal plus a VT100/xterm emulator, rendered inside
//! RustyDocker. `docker exec -it <container> sh` runs in a PTY; output is
//! parsed by `alacritty_terminal`, keystrokes are forwarded as escape
//! sequences, and there is no external terminal popup. `docker-core` contracts
//! are unchanged.
//!
//! Rendering is monochrome (the app's theme); the emulator still parses full
//! ANSI styling, scrollback, alternate screen, etc. We simply don't paint
//! shell-provided colours.

use std::io::Write;

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::Processor;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

const HISTORY: usize = 10_000;
pub const DEFAULT_ROWS: usize = 24;
pub const DEFAULT_COLS: usize = 80;

/// Embedded terminal emulator + PTY session.
pub struct Terminal {
    term: Term<VoidListener>,
    processor: Processor,
    writer: Box<dyn Write + Send>,
    /// PTY master; used by `resize`.
    #[allow(dead_code)]
    master: Box<dyn MasterPty>,
    child: Option<Box<dyn Child + Send>>,
    /// Current viewport rows; used by `resize`.
    #[allow(dead_code)]
    pub rows: usize,
    /// Current viewport columns; used by `resize`.
    #[allow(dead_code)]
    pub cols: usize,
    pub ended: bool,
}

#[derive(Clone, Copy)]
struct TermDim {
    columns: usize,
    screen_lines: usize,
    total_lines: usize,
}

impl Dimensions for TermDim {
    fn total_lines(&self) -> usize {
        self.total_lines
    }
    fn screen_lines(&self) -> usize {
        self.screen_lines
    }
    fn columns(&self) -> usize {
        self.columns
    }
    fn last_column(&self) -> Column {
        Column(self.columns.saturating_sub(1))
    }
    fn topmost_line(&self) -> Line {
        Line(-(self.history_size() as i32))
    }
    fn bottommost_line(&self) -> Line {
        Line(self.screen_lines as i32 - 1)
    }
}

impl Terminal {
    /// Spawn `docker exec -it <container> sh` in a PTY.
    /// Returns a receiver for raw output bytes; feed `advance`.
    pub fn spawn(
        host: &str,
        container: &str,
        rows: usize,
        cols: usize,
    ) -> Result<(Terminal, async_channel::Receiver<Vec<u8>>), String> {
        if container.trim().is_empty() {
            return Err("no container selected".to_owned());
        }
        let rows = rows.max(1);
        let cols = cols.max(1);

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: rows as u16,
                cols: cols as u16,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|err| format!("cannot open pty: {err}"))?;

        let mut cmd = CommandBuilder::new("docker");
        cmd.arg("--host");
        cmd.arg(host);
        cmd.arg("exec");
        cmd.arg("-it");
        cmd.arg(container);
        cmd.arg("sh");
        cmd.env("TERM", "xterm-256color");
        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|err| format!("cannot start container shell: {err}"))?;
        drop(pair.slave);

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|err| format!("cannot read pty: {err}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|err| format!("cannot write pty: {err}"))?;
        let master = pair.master;

        let (tx, rx) = async_channel::unbounded::<Vec<u8>>();
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match std::io::Read::read(&mut reader, &mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let _ = tx.send_blocking(buf[..n].to_vec());
                    }
                    Err(_) => break,
                }
            }
        });

        let dim = TermDim {
            columns: cols,
            screen_lines: rows,
            total_lines: rows + HISTORY,
        };
        let config = Config {
            scrolling_history: HISTORY,
            ..Default::default()
        };
        let term = Term::new(config, &dim, VoidListener);

        Ok((
            Terminal {
                term,
                processor: Processor::new(),
                writer,
                master,
                child: Some(child),
                rows,
                cols,
                ended: false,
            },
            rx,
        ))
    }

    /// Feed raw bytes from the PTY into the emulator.
    pub fn advance(&mut self, bytes: &[u8]) {
        self.processor.advance(&mut self.term, bytes);
    }

    /// Write raw bytes to the PTY (keystrokes, paste, …).
    pub fn write(&mut self, bytes: &[u8]) {
        let _ = self.writer.write_all(bytes);
        let _ = self.writer.flush();
    }

    /// Send a keystroke already converted to terminal escape sequences.
    pub fn write_key(&mut self, bytes: &[u8]) {
        self.write(bytes);
    }

    /// Cursor-key mode (application cursor).
    pub fn app_cursor(&self) -> bool {
        self.term.mode().contains(TermMode::APP_CURSOR)
    }

    /// Bracketed paste mode.
    pub fn bracketed_paste(&self) -> bool {
        self.term.mode().contains(TermMode::BRACKETED_PASTE)
    }

    /// Paste text into the shell.
    pub fn paste(&mut self, text: &str) {
        if self.bracketed_paste() {
            self.write(b"\x1b[200~");
            self.write(text.as_bytes());
            self.write(b"\x1b[201~");
        } else {
            self.write(text.as_bytes());
        }
    }

    /// Resize the emulator and PTY.
    #[allow(dead_code)]
    pub fn resize(&mut self, rows: usize, cols: usize) {
        let rows = rows.max(1);
        let cols = cols.max(1);
        if rows == self.rows && cols == self.cols {
            return;
        }
        self.rows = rows;
        self.cols = cols;
        let dim = TermDim {
            columns: cols,
            screen_lines: rows,
            total_lines: rows + HISTORY,
        };
        self.term.resize(dim);
        let _ = self.master.resize(PtySize {
            rows: rows as u16,
            cols: cols as u16,
            pixel_width: 0,
            pixel_height: 0,
        });
    }

    /// Scroll the scrollback viewport. Positive `delta` scrolls up.
    pub fn scroll(&mut self, delta: i32) {
        self.term.scroll_display(Scroll::Delta(delta));
    }

    /// Current scrollback offset (0 = bottom).
    pub fn display_offset(&self) -> usize {
        self.term.grid().display_offset()
    }

    /// Number of visible rows.
    pub fn screen_lines(&self) -> usize {
        self.term.grid().screen_lines()
    }

    /// Number of columns.
    pub fn columns(&self) -> usize {
        self.term.grid().columns()
    }

    /// Render the visible grid to monochrome text lines.
    pub fn render_lines(&self) -> Vec<String> {
        let renderable = self.term.renderable_content();
        let screen = renderable.cursor; // keep cursor read; not painted
        let _ = screen;
        let rows = self.term.grid().screen_lines();
        let cols = self.term.grid().columns();
        let mut lines: Vec<Vec<char>> = vec![vec![' '; cols]; rows];

        for indexed in renderable.display_iter {
            let line = indexed.point.line.0;
            if line < 0 {
                continue;
            }
            let line = line as usize;
            if line >= rows {
                continue;
            }
            let col = indexed.point.column.0;
            if col >= cols {
                continue;
            }
            if indexed.cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                continue;
            }
            if indexed.cell.flags.contains(Flags::HIDDEN) {
                continue;
            }
            lines[line][col] = indexed.cell.c;
        }

        lines
            .into_iter()
            .map(|row| row.into_iter().collect::<String>())
            .collect()
    }

    /// Kill the child shell.
    pub fn kill(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.ended = true;
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.kill();
    }
}

// ---- keyboard → PTY ---------------------------------------------------------

/// Convert a GPUI keystroke into bytes/escape sequences for the PTY.
///
/// `app_cursor` reflects `TermMode::APP_CURSOR`. Returns empty for keys that
/// should not be sent (e.g. unknown keys). This is a proper terminal: keys are
/// forwarded; no app-level keyboard shortcuts are involved.
pub fn key_to_bytes(ks: &gpui::Keystroke, app_cursor: bool) -> Vec<u8> {
    let m = &ks.modifiers;
    let key = ks.key.as_str();

    // special keys first
    match key {
        "enter" => return vec![b'\r'],
        "escape" => return vec![0x1b],
        "backspace" => {
            if m.control {
                return vec![0x08];
            }
            return vec![0x7f];
        }
        "tab" => {
            if m.shift {
                return b"\x1b[Z".to_vec();
            }
            return vec![b'\t'];
        }
        "space" => {
            if m.control {
                return vec![0x00];
            }
            if m.alt {
                return vec![0x1b, b' '];
            }
            return vec![b' '];
        }
        "up" => return arrow(b'A', m, app_cursor),
        "down" => return arrow(b'B', m, app_cursor),
        "right" => return arrow(b'C', m, app_cursor),
        "left" => return arrow(b'D', m, app_cursor),
        "home" => return b"\x1b[H".to_vec(),
        "end" => return b"\x1b[F".to_vec(),
        "delete" => return b"\x1b[3~".to_vec(),
        "insert" => return b"\x1b[2~".to_vec(),
        "pageup" => return b"\x1b[5~".to_vec(),
        "pagedown" => return b"\x1b[6~".to_vec(),
        "f1" => return b"\x1bOP".to_vec(),
        "f2" => return b"\x1bOQ".to_vec(),
        "f3" => return b"\x1bOR".to_vec(),
        "f4" => return b"\x1bOS".to_vec(),
        _ => {}
    }

    // control sequences
    if m.control
        && let Some(c) = key.chars().next()
    {
        if c.is_ascii_alphabetic() {
            return vec![(c.to_ascii_lowercase() as u8) - b'a' + 1];
        }
        match c {
            '@' => return vec![0x00],
            '[' => return vec![0x1b],
            '\\' => return vec![0x1c],
            ']' => return vec![0x1d],
            '^' => return vec![0x1e],
            '_' => return vec![0x1f],
            ' ' => return vec![0x00],
            _ => {}
        }
    }

    // printable
    let printable = ks
        .key_char
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(if key.len() == 1 { key } else { "" });
    if printable.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    if m.alt {
        out.push(0x1b);
    }
    out.extend_from_slice(printable.as_bytes());
    out
}

fn arrow(code: u8, m: &gpui::Modifiers, app_cursor: bool) -> Vec<u8> {
    // modifiers: CSI 1;<mod><code>
    let mut mods = 1u8;
    if m.shift {
        mods += 1;
    }
    if m.alt {
        mods += 2;
    }
    if m.control {
        mods += 4;
    }
    if mods > 1 {
        let mut v = b"\x1b[1;".to_vec();
        v.extend_from_slice(mods.to_string().as_bytes());
        v.push(code);
        return v;
    }
    if app_cursor {
        return vec![0x1b, b'O', code];
    }
    vec![0x1b, b'[', code]
}
