// (C) 2025 - Enzo Lombardi

//! Terminal abstraction layer for turbo-vision.
//!
//! This module provides the [`Terminal`] type which handles all interaction
//! with the physical terminal including:
//! - Raw mode management and alternate screen
//! - Double-buffered rendering for flicker-free updates
//! - Event polling (keyboard, mouse, resize)
//! - Mouse capture and tracking
//! - Clipping region management
//! - ANSI dump support for debugging
//!
//! # Backend Architecture
//!
//! The terminal uses a [`Backend`] trait to abstract low-level I/O operations,
//! allowing turbo-vision to work with different terminal transports:
//!
//! - [`CrosstermBackend`] - Local terminal via crossterm (default)
//! - A remote backend, such as the `tv-extensions` crate's SSH backend
//!
//! # Examples
//!
//! Basic terminal usage:
//!
//! ```rust,no_run
//! use turbo_vision::terminal::Terminal;
//! use turbo_vision::core::error::Result;
//!
//! fn main() -> Result<()> {
//!     let mut terminal = Terminal::init()?;
//!
//!     // Use terminal for rendering...
//!
//!     terminal.shutdown()?;
//!     Ok(())
//! }
//! ```
//!
//! Using a custom backend:
//!
//! ```rust,no_run
//! use turbo_vision::terminal::{Terminal, CrosstermBackend};
//! use turbo_vision::core::error::Result;
//!
//! fn main() -> Result<()> {
//!     let backend = CrosstermBackend::new()?;
//!     let mut terminal = Terminal::with_backend(Box::new(backend))?;
//!     // ...
//!     terminal.shutdown()?;
//!     Ok(())
//! }
//! ```

mod backend;
#[cfg(feature = "native")]
mod crossterm_backend;

mod input_parser;

pub use backend::{Backend, Capabilities};
#[cfg(feature = "native")]
pub use crossterm_backend::{CrosstermBackend, restore_terminal};

pub use input_parser::InputParser;

use crate::core::ansi_dump;
use crate::core::draw::Cell;
use crate::core::error::Result;
use crate::core::event::Event;
use crate::core::geometry::{Point, Rect};
use crate::core::palette::Attr;
use std::io::{self, Write};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

/// Build the full SGR escape for a cell run: a reset, truecolor fg/bg, then any
/// style flags. The leading `0` reset prevents a previous run's style from
/// bleeding, since each run re-emits absolute colors.
/// Style order: bold(1), dim(2), italic(3), underline(4), reverse(7), strikethrough(9).
fn attr_to_sgr(attr: Attr) -> String {
    use crate::core::palette::Style;
    let (fg_r, fg_g, fg_b) = attr.fg.to_rgb();
    let (bg_r, bg_g, bg_b) = attr.bg.to_rgb();
    let mut s = format!("\x1b[0;38;2;{fg_r};{fg_g};{fg_b};48;2;{bg_r};{bg_g};{bg_b}");
    if attr.style.contains(Style::BOLD) {
        s.push_str(";1");
    }
    if attr.style.contains(Style::DIM) {
        s.push_str(";2");
    }
    if attr.style.contains(Style::ITALIC) {
        s.push_str(";3");
    }
    if attr.style.contains(Style::UNDERLINE) {
        s.push_str(";4");
    }
    if attr.style.contains(Style::REVERSE) {
        s.push_str(";7");
    }
    if attr.style.contains(Style::STRIKETHROUGH) {
        s.push_str(";9");
    }
    s.push('m');
    s
}

/// Terminal abstraction for rendering and input handling.
///
/// The Terminal provides a high-level interface for TUI applications,
/// managing double-buffered rendering, clipping regions, and event handling.
/// Low-level I/O is delegated to a [`Backend`] implementation.
/// The diff-buffer cell that matches no real content, so every screen cell
/// is resent on the next flush.
///
/// It must not be the default empty cell (`' '` at `0x07`): a view that
/// fills with LightGray-on-Black spaces would compare equal to it and be
/// silently skipped, leaving whatever was on the terminal underneath.
const FORCE_REDRAW_CELL: Cell = Cell::new('\0', Attr::from_u8(0xFF));

/// Which capture the user asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureKind {
    /// Ctrl+F12: an image of the screen.
    Png,
    /// F12: a text dump of the screen with ANSI colours.
    Ansi,
}

/// Called with the kind of capture and the terminal to capture. Install one
/// with [`Terminal::set_capture_hook`].
pub type CaptureHook = Box<dyn FnMut(CaptureKind, &Terminal) + Send>;

pub struct Terminal {
    backend: Box<dyn Backend>,
    buffer: Vec<Vec<Cell>>,
    prev_buffer: Vec<Vec<Cell>>,
    width: u16,
    height: u16,
    clip_stack: Vec<Rect>,
    /// Origins pushed by the owners of the view currently drawing; every
    /// coordinate a view passes in is local and is shifted by their sum
    /// (Borland: the owner chain walked by `TView::writeLine`).
    origin_stack: Vec<Point>,
    pending_event: Option<Event>,
    /// Receiver for events queued through [`event_injector`](Self::event_injector).
    injected_rx: Option<Receiver<Event>>,
    /// The sending half of `injected_rx`, kept so every `event_injector`
    /// call hands out a clone of one channel.
    injected_tx: Option<std::sync::mpsc::Sender<Event>>,
    /// Installed with [`set_capture_hook`](Self::set_capture_hook); tried
    /// before the built-in capture by Ctrl+F12, F12, `CM_SCREENSHOT`, and
    /// injected capture chords.
    capture_hook: Option<CaptureHook>,
    /// The screen cell the cursor was asked to show at, or `None` while it
    /// is asked to be hidden. `show_cursor` and `hide_cursor` only set this;
    /// `flush` sends it to the backend, after the cells.
    cursor: Option<(u16, u16)>,
    /// The cursor state the backend was last sent (`None`: hidden, as every
    /// backend starts). `flush` compares it with `cursor` so a cursor that
    /// only moved still moves, and an unchanged one costs nothing.
    ///
    /// The cursor is therefore re-sent only when the request changes or
    /// after a frame that wrote cells. Bytes that move or show the real
    /// cursor behind `Terminal`'s back leave it wrong until then; send such
    /// bytes through [`write_raw`](Terminal::write_raw), which puts the
    /// cursor back.
    shown_cursor: Option<(u16, u16)>,
    /// Set with [`set_redraw_after_pause`](Self::set_redraw_after_pause).
    redraw_pause: Option<Duration>,
    /// When the last key or mouse press came, while `redraw_pause` is set.
    last_input: Option<Instant>,
}

impl Terminal {
    /// Initializes a new terminal instance using the default crossterm backend.
    ///
    /// This function sets up the terminal for full-screen TUI operation by:
    /// - Enabling raw mode (no line buffering, no echo)
    /// - Entering alternate screen buffer
    /// - Hiding the cursor
    /// - Enabling mouse capture
    /// - Creating double buffers for flicker-free rendering
    ///
    /// The terminal is automatically restored to normal mode when dropped,
    /// but it's recommended to call [`shutdown()`](Self::shutdown) explicitly
    /// for better error handling.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Terminal capabilities cannot be queried
    /// - Raw mode cannot be enabled
    /// - Alternate screen cannot be entered
    /// - Mouse capture cannot be enabled
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use turbo_vision::terminal::Terminal;
    /// use turbo_vision::core::error::Result;
    ///
    /// fn main() -> Result<()> {
    ///     let mut terminal = Terminal::init()?;
    ///     // Terminal is now in raw mode with alternate screen
    ///     terminal.shutdown()?;
    ///     Ok(())
    /// }
    /// ```
    #[cfg(feature = "native")]
    pub fn init() -> Result<Self> {
        let backend = CrosstermBackend::new()?;
        Self::with_backend(Box::new(backend))
    }

    /// Initializes a new terminal instance with a custom backend.
    ///
    /// This allows using alternative backends for remote terminal access,
    /// such as the `tv-extensions` crate's SSH backend.
    ///
    /// # Arguments
    ///
    /// * `backend` - The backend implementation to use for I/O.
    ///
    /// # Errors
    ///
    /// Returns an error if initialization fails.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use turbo_vision::terminal::{Terminal, CrosstermBackend};
    /// use turbo_vision::core::error::Result;
    ///
    /// fn main() -> Result<()> {
    ///     let backend = CrosstermBackend::new()?;
    ///     let mut terminal = Terminal::with_backend(Box::new(backend))?;
    ///     terminal.shutdown()?;
    ///     Ok(())
    /// }
    /// ```
    pub fn with_backend(mut backend: Box<dyn Backend>) -> Result<Self> {
        backend.init()?;

        let (width, height) = backend.size()?;
        let empty_cell = Cell::new(' ', Attr::from_u8(0x07));
        let buffer = vec![vec![empty_cell; width as usize]; height as usize];
        // The diff buffer starts on a cell that matches no real content, so
        // the first flush paints the whole screen. Filling it with
        // `empty_cell` instead would make every LightGray-on-Black space a
        // view draws compare equal and be skipped, leaving the host
        // terminal's own background showing through — the same trap
        // `force_full_redraw` and `resize` already avoid.
        let prev_buffer = vec![vec![FORCE_REDRAW_CELL; width as usize]; height as usize];

        Ok(Self {
            backend,
            buffer,
            prev_buffer,
            width,
            height,
            clip_stack: Vec::new(),
            origin_stack: Vec::new(),
            pending_event: None,
            injected_rx: None,
            injected_tx: None,
            capture_hook: None,
            cursor: None,
            shown_cursor: None,
            redraw_pause: None,
            last_input: None,
        })
    }

    /// Shuts down the terminal and restores normal mode.
    ///
    /// This function restores the terminal to its original state by:
    /// - Disabling mouse capture
    /// - Showing the cursor
    /// - Leaving alternate screen buffer
    /// - Disabling raw mode
    ///
    /// # Errors
    ///
    /// Returns an error if terminal restoration fails. In most cases, the
    /// terminal will still be usable even if an error occurs.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// # use turbo_vision::terminal::Terminal;
    /// # use turbo_vision::core::error::Result;
    /// # fn main() -> Result<()> {
    /// let mut terminal = Terminal::init()?;
    /// // Use terminal...
    /// terminal.shutdown()?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn shutdown(&mut self) -> Result<()> {
        self.backend.cleanup()?;
        Ok(())
    }

    /// Suspend the terminal (for Ctrl+Z handling).
    ///
    /// Restores terminal to normal mode while keeping the Terminal struct alive.
    /// Call [`resume()`](Self::resume) to return to TUI mode.
    pub fn suspend(&mut self) -> Result<()> {
        self.backend.suspend()?;
        Ok(())
    }

    /// Resume the terminal after suspension.
    ///
    /// Re-initializes terminal state and forces full screen redraw.
    pub fn resume(&mut self) -> Result<()> {
        self.backend.resume()?;
        // Re-entering the screen hides the cursor; the next flush shows the
        // requested one again.
        self.shown_cursor = None;

        // Force full screen redraw by clearing prev_buffer
        let empty_cell = Cell::new(' ', Attr::from_u8(0x07));
        for row in &mut self.prev_buffer {
            row.fill(empty_cell);
        }

        Ok(())
    }

    /// Whether the backend says an embedder steps the application; see
    /// [`Backend::is_host_driven`].
    pub(crate) fn backend_is_host_driven(&self) -> bool {
        self.backend.is_host_driven()
    }

    /// Get terminal size.
    pub fn size(&self) -> (i16, i16) {
        (self.width as i16, self.height as i16)
    }

    /// Query actual terminal size from the system.
    ///
    /// This is useful for detecting manual resizes. Prefer
    /// [`backend_size`](Self::backend_size) when a Terminal instance is
    /// available: this static version always asks crossterm, which is wrong
    /// for non-local backends (e.g. a remote session served by the
    /// `tv-extensions` crate's SSH backend).
    #[cfg(feature = "native")]
    pub fn query_size() -> io::Result<(i16, i16)> {
        let (width, height) = crossterm::terminal::size()?;
        Ok((width as i16, height as i16))
    }

    /// Query the size reported by this terminal's backend.
    ///
    /// Unlike [`query_size`](Self::query_size), this respects the active
    /// backend, so a remote session (e.g. over the `tv-extensions` crate's
    /// SSH backend) reports its client's window size.
    pub fn backend_size(&self) -> io::Result<(i16, i16)> {
        let (width, height) = self.backend.size()?;
        Ok((width as i16, height as i16))
    }

    /// Query terminal cell aspect ratio for shadow proportions (static version).
    ///
    /// Returns `(horizontal, vertical)` shadow multipliers to make shadows
    /// appear visually proportional. This static version can be called before
    /// a Terminal instance is created.
    #[cfg(feature = "native")]
    pub fn query_cell_aspect_ratio() -> (i16, i16) {
        use crossterm::terminal::window_size;

        if let Ok(ws) = window_size() {
            if ws.width > 0 && ws.height > 0 && ws.columns > 0 && ws.rows > 0 {
                let cell_width = f32::from(ws.width) / f32::from(ws.columns);
                let cell_height = f32::from(ws.height) / f32::from(ws.rows);

                if cell_width > 0.0 {
                    let ratio = (cell_height / cell_width).round() as i16;
                    return (ratio.max(1), 1);
                }
            }
        }
        // Fallback: typical terminal fonts are ~10x16 pixels (1.6:1 ratio)
        (2, 1)
    }

    /// Without `native` there is no terminal to query; use the same fallback
    /// ratio the native path falls back to when the terminal doesn't report
    /// pixel sizes.
    #[cfg(not(feature = "native"))]
    pub fn query_cell_aspect_ratio() -> (i16, i16) {
        (2, 1)
    }

    /// Query terminal cell aspect ratio for shadow proportions (instance version).
    ///
    /// Returns `(horizontal, vertical)` shadow multipliers to make shadows
    /// appear visually proportional.
    pub fn cell_aspect_ratio(&self) -> (i16, i16) {
        self.backend.cell_aspect_ratio()
    }

    /// Resize the terminal buffers.
    ///
    /// Recreates buffers and forces a complete redraw.
    pub fn resize(&mut self, new_width: u16, new_height: u16) {
        self.width = new_width;
        self.height = new_height;

        // Recreate buffers with new size
        let empty_cell = Cell::new(' ', Attr::from_u8(0x07));
        self.buffer = vec![vec![empty_cell; new_width as usize]; new_height as usize];

        // Use a different cell for prev_buffer to force complete redraw
        self.prev_buffer = vec![vec![FORCE_REDRAW_CELL; new_width as usize]; new_height as usize];

        // Clear the screen
        let _ = self.backend.clear_screen();
    }

    /// Set the ESC timeout in milliseconds.
    ///
    /// This controls how long the terminal waits after ESC to detect
    /// ESC+letter sequences.
    pub fn set_esc_timeout(&mut self, timeout_ms: u64) {
        // Only the crossterm backend has an ESC-disambiguation timeout;
        // other backends ignore the setting
        #[cfg(feature = "native")]
        {
            if let Some(ct_backend) = self.backend_as_crossterm_mut() {
                ct_backend.set_esc_timeout(timeout_ms);
            }
        }
        #[cfg(not(feature = "native"))]
        let _ = timeout_ms;
    }

    /// Get a mutable reference to the backend as `CrosstermBackend`, if applicable.
    #[cfg(feature = "native")]
    fn backend_as_crossterm_mut(&mut self) -> Option<&mut CrosstermBackend> {
        self.backend.as_any_mut().downcast_mut::<CrosstermBackend>()
    }

    /// Force a full screen redraw on the next flush.
    ///
    /// This clears the internal `prev_buffer`, forcing all cells to be resent
    /// to the terminal on the next [`flush()`](Self::flush) call.
    pub fn force_full_redraw(&mut self) {
        for row in &mut self.prev_buffer {
            row.fill(FORCE_REDRAW_CELL);
        }
    }

    /// Send the whole screen again at the first key or mouse press after a
    /// pause of this length; `None`, the default, never does.
    ///
    /// A terminal can clear its window by itself (Cmd+K in macOS terminals)
    /// without telling the program. As only changed cells are sent, the
    /// screen then stays broken. With a pause of about a second it is whole
    /// again at the next key, at the cost of one full frame. Mouse moves do
    /// not count, since a full frame would undo a selection made with the
    /// terminal.
    ///
    /// Input is seen by [`poll_event`](Self::poll_event). An embedder that
    /// hands events to
    /// [`Application::step`](crate::app::Application::step) calls
    /// [`force_full_redraw`](Self::force_full_redraw) itself.
    pub fn set_redraw_after_pause(&mut self, pause: Option<Duration>) {
        self.redraw_pause = pause;
        self.last_input = None;
    }

    /// Have the next flush send all cells when `event`, at `now`, is the first
    /// input after the pause.
    fn note_input(&mut self, event: &Event, now: Instant) {
        use crate::core::event::EventType;

        let Some(pause) = self.redraw_pause else {
            return;
        };
        if matches!(event.what, EventType::Keyboard | EventType::MouseDown) {
            let last = self.last_input.replace(now);
            if last.is_none_or(|last| now.saturating_duration_since(last) >= pause) {
                self.force_full_redraw();
            }
        }
    }

    /// Push a clipping region, given in the caller's local coordinates, onto
    /// the stack. It is stored in screen coordinates.
    pub fn push_clip(&mut self, mut rect: Rect) {
        let o = self.origin();
        rect.move_by(o.x, o.y);
        self.clip_stack.push(rect);
    }

    /// Push an owner origin: coordinates passed to the write, read and cursor
    /// methods are shifted by the sum of the pushed origins until `pop_origin`.
    /// A group pushes each child's `bounds().a` around the child's `draw`.
    pub fn push_origin(&mut self, origin: Point) {
        self.origin_stack.push(origin);
    }

    /// Pop the origin pushed by the matching `push_origin`.
    pub fn pop_origin(&mut self) {
        self.origin_stack.pop();
    }

    /// Draw a view in its own coordinate space: push its origin, call `draw`,
    /// pop. Use this whenever code outside the view tree draws a top-level
    /// view itself (`app.terminal.draw_view(&mut app.desktop)`); calling
    /// `view.draw(&mut terminal)` directly paints it at the current origin.
    pub fn draw_view(&mut self, view: &mut (impl crate::views::View + ?Sized)) {
        self.push_origin(view.bounds().a);
        view.draw(self);
        self.pop_origin();
    }

    /// The accumulated origin: where the current local `(0, 0)` is on screen.
    pub fn origin(&self) -> Point {
        self.origin_stack.iter().fold(Point::new(0, 0), |acc, p| {
            Point::new(acc.x + p.x, acc.y + p.y)
        })
    }

    /// Pop a clipping region from the stack.
    pub fn pop_clip(&mut self) {
        self.clip_stack.pop();
    }

    /// Get the current effective clipping region (intersection of all regions on stack).
    fn get_clip_rect(&self) -> Option<Rect> {
        if self.clip_stack.is_empty() {
            None
        } else {
            let mut result = self.clip_stack[0];
            for clip in &self.clip_stack[1..] {
                result = result.intersect(clip);
            }
            Some(result)
        }
    }

    /// Check if a point is within the current clipping region.
    fn is_clipped(&self, x: i16, y: i16) -> bool {
        if let Some(clip) = self.get_clip_rect() {
            !clip.contains(Point::new(x, y))
        } else {
            false
        }
    }

    /// Write a cell at a local position; it is shifted by the pushed origins
    /// and dropped if it lands outside the screen or the clip region.
    pub fn write_cell(&mut self, x: i16, y: i16, cell: Cell) {
        let o = self.origin();
        let (sx, sy) = (x + o.x, y + o.y);
        if sx < 0 || sy < 0 || sx >= self.width as i16 || sy >= self.height as i16 {
            return;
        }
        if self.is_clipped(sx, sy) {
            return;
        }
        self.buffer[sy as usize][sx as usize] = cell;
    }

    /// Write a run of cells starting at a local position; each cell is
    /// shifted by the pushed origins and clipped individually.
    pub fn write_line(&mut self, x: i16, y: i16, cells: &[Cell]) {
        let o = self.origin();
        let sy = y + o.y;
        if sy < 0 || sy >= self.height as i16 {
            return;
        }
        for (i, cell) in cells.iter().enumerate() {
            let sx = x + o.x + i as i16;
            if sx < 0 || sx >= self.width as i16 {
                continue;
            }
            if !self.is_clipped(sx, sy) {
                self.buffer[sy as usize][sx as usize] = *cell;
            }
        }
    }

    /// Read a cell from the buffer at the given position.
    ///
    /// Returns `None` if coordinates are out of bounds.
    pub fn read_cell(&self, x: i16, y: i16) -> Option<Cell> {
        let o = self.origin();
        let (x, y) = (x + o.x, y + o.y);
        if x < 0 || y < 0 || x >= self.width as i16 || y >= self.height as i16 {
            return None;
        }
        Some(self.buffer[y as usize][x as usize])
    }

    /// Clear the entire screen buffer.
    pub fn clear(&mut self) {
        let empty_cell = Cell::new(' ', Attr::from_u8(0x07));
        for row in &mut self.buffer {
            row.fill(empty_cell);
        }
    }

    /// Flush changes to the terminal.
    ///
    /// This performs differential rendering, only sending changed cells
    /// to the terminal for optimal performance.
    pub fn flush(&mut self) -> io::Result<()> {
        // Build output in a buffer, then send through backend
        let mut output = Vec::new();

        for y in 0..self.height as usize {
            let mut x = 0;
            while x < self.width as usize {
                // Find the start of a changed region
                if self.buffer[y][x] == self.prev_buffer[y][x] {
                    x += 1;
                    continue;
                }

                // Find the end of the changed region
                let start_x = x;
                let current_attr = self.buffer[y][x].attr;

                while x < self.width as usize
                    && self.buffer[y][x] != self.prev_buffer[y][x]
                    && self.buffer[y][x].attr == current_attr
                {
                    x += 1;
                }

                // Move cursor: ESC[row;colH (1-indexed)
                write!(output, "\x1b[{};{}H", y + 1, start_x + 1)?;

                // Full SGR for this run (reset + truecolor + style).
                output.extend_from_slice(attr_to_sgr(current_attr).as_bytes());

                // Write the changed characters
                for cell in &self.buffer[y][start_x..x] {
                    let ch = cell.ch;
                    // Skip zero-width padding cells (placed after wide characters)
                    if ch == '\0' {
                        continue;
                    }
                    // Encode character as UTF-8
                    let mut buf = [0u8; 4];
                    let encoded = ch.encode_utf8(&mut buf);
                    output.extend_from_slice(encoded.as_bytes());
                }
            }
        }

        // Send through backend. Writing cells moves the cursor, so hide it
        // while they go out (it would sweep across the screen). Then the
        // cursor goes where it was last asked for, once per frame, so it
        // never shows at its new place over stale cells. With nothing to
        // write and the cursor where it was, nothing but the flush goes out.
        if !output.is_empty() {
            self.backend.hide_cursor()?;
            self.shown_cursor = None;
            self.backend.write_raw(&output)?;
        }
        self.emit_cursor()?;
        self.backend.flush()?;

        // Copy current buffer to previous buffer
        self.prev_buffer.clone_from(&self.buffer);

        Ok(())
    }

    /// Ask for the cursor at a local position, shifted by the pushed
    /// origins. A cursor that lands off screen is hidden instead.
    ///
    /// Only the request is recorded: the next [`flush`](Self::flush) sends
    /// it, after the frame's cells, so views can set and reset the cursor
    /// while they draw without it flickering. A loop that drives the
    /// terminal itself must set the cursor before it flushes. The cursor is
    /// re-sent only when the request changes or after a frame that wrote
    /// cells, so bytes that move the real cursor belong in
    /// [`write_raw`](Self::write_raw). Never fails; the `Result` is kept for
    /// compatibility.
    pub fn show_cursor(&mut self, x: i16, y: i16) -> io::Result<()> {
        let o = self.origin();
        let (sx, sy) = (x + o.x, y + o.y);
        if sx < 0 || sy < 0 || sx >= self.width as i16 || sy >= self.height as i16 {
            return self.hide_cursor();
        }
        self.cursor = Some((sx as u16, sy as u16));
        Ok(())
    }

    /// Ask for the cursor to be hidden. Like
    /// [`show_cursor`](Self::show_cursor), this takes effect on the next
    /// [`flush`](Self::flush), and is re-sent only when the request changes
    /// or after a frame that wrote cells.
    pub fn hide_cursor(&mut self) -> io::Result<()> {
        self.cursor = None;
        Ok(())
    }

    /// Send the requested cursor state to the backend if it differs from
    /// what the backend was last sent.
    fn emit_cursor(&mut self) -> io::Result<()> {
        if self.cursor == self.shown_cursor {
            return Ok(());
        }
        match self.cursor {
            Some((x, y)) => self.backend.show_cursor(x, y)?,
            None => self.backend.hide_cursor()?,
        }
        self.shown_cursor = self.cursor;
        Ok(())
    }

    /// The screen cell the cursor was asked to show at, or `None` while it
    /// is hidden. Screen coordinates: the pushed origins are already applied.
    pub fn cursor(&self) -> Option<(u16, u16)> {
        self.cursor
    }

    /// Run `f` with the cursor hidden, then put the cursor back where it was
    /// asked for before, however `f` returns. Both take effect on a flush:
    /// the popup's own, and the next one after it closes.
    ///
    /// For popups and menus that run their own loop and own the input while
    /// they are up (Borland hides the cursor under them): the control
    /// underneath keeps its cursor, but it must not show through the popup.
    pub fn with_cursor_hidden<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let saved = self.cursor;
        let _ = self.hide_cursor();
        let result = f(self);
        self.cursor = saved;
        result
    }

    /// Put an event in the queue for next iteration.
    ///
    /// This allows re-queuing events, matching Borland's `TProgram::putEvent()`.
    pub fn put_event(&mut self, event: Event) {
        self.pending_event = Some(event);
    }

    /// A sender that queues events for [`poll_event`](Self::poll_event), as
    /// if they had been typed. Safe to use from another thread; every call
    /// returns a clone of the same channel, and injected events are served
    /// after a [`put_event`](Self::put_event) one and before the backend's.
    ///
    /// This is the hook automation and remote-input listeners (e.g. the
    /// `tv-extensions` crate's `remote_input` module) build on.
    /// Injected Ctrl+F12 and F12 *key* events are served as captures (see
    /// [`set_capture_hook`](Self::set_capture_hook)) and are not returned by
    /// `poll_event`; any other event, including a command whose `key_code`
    /// happens to collide with those codes, passes through unchanged.
    pub fn event_injector(&mut self) -> std::sync::mpsc::Sender<Event> {
        if let Some(tx) = &self.injected_tx {
            return tx.clone();
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.injected_rx = Some(rx);
        self.injected_tx = Some(tx.clone());
        tx
    }

    /// Handle Ctrl+F12 and F12 with `hook` instead of the built-in capture.
    /// The hook gets the whole terminal, so it can read `buffer()` and
    /// `size()`. Replaces any earlier hook.
    pub fn set_capture_hook(&mut self, hook: CaptureHook) {
        self.capture_hook = Some(hook);
    }

    /// Remove the capture hook, returning it.
    pub fn clear_capture_hook(&mut self) -> Option<CaptureHook> {
        self.capture_hook.take()
    }

    /// Run the capture hook for `kind`. Returns `false`, doing nothing,
    /// when no hook is installed.
    pub fn run_capture_hook(&mut self, kind: CaptureKind) -> bool {
        let Some(mut hook) = self.capture_hook.take() else {
            return false;
        };
        hook(kind, self);
        self.capture_hook = Some(hook);
        true
    }

    /// Poll for an event with timeout.
    pub fn poll_event(&mut self, timeout: Duration) -> io::Result<Option<Event>> {
        let event = self.next_event(timeout)?;
        if let Some(event) = &event {
            self.note_input(event, Instant::now());
        }
        Ok(event)
    }

    fn next_event(&mut self, timeout: Duration) -> io::Result<Option<Event>> {
        // Check for pending event first
        if let Some(event) = self.pending_event.take() {
            return Ok(Some(event));
        }

        // Then a timed event that has come due (a view acting after a delay,
        // such as a key-pressed button sending its command once it has been
        // seen pushed in). The clock is read only when one is queued.
        let next_due = crate::core::timed_event::next_due();
        if next_due.is_some() {
            if let Some(event) = crate::core::timed_event::take_due(Instant::now()) {
                return Ok(Some(event));
            }
        }

        // Then any event injected by the remote-input listener. The capture
        // chords are served here rather than in the application's command
        // handling, so that an example driving its own event loop can still be
        // captured by automation.
        let injected = self.injected_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(event) = injected {
            if event.what == crate::core::event::EventType::Keyboard {
                match event.key_code {
                    crate::core::event::KB_CTRL_F12 => {
                        self.capture_injected(true);
                        return Ok(None);
                    }
                    crate::core::event::KB_F12 => {
                        self.capture_injected(false);
                        return Ok(None);
                    }
                    _ => {}
                }
            }
            return Ok(Some(event));
        }

        // Wait no longer than the next timed event, and serve it if it came
        // due while the backend had nothing.
        let Some(due) = next_due else {
            return self.backend.poll_event(timeout);
        };
        let timeout = timeout.min(due.saturating_duration_since(Instant::now()));
        match self.backend.poll_event(timeout)? {
            Some(event) => Ok(Some(event)),
            None => Ok(crate::core::timed_event::take_due(Instant::now())),
        }
    }

    /// Save a timestamped capture of the screen in the working directory.
    ///
    /// Serves the `CTRL+F12` (PNG) and `F12` (ANSI dump) chords arriving over
    /// the remote-input listener; failures are logged and otherwise ignored,
    /// since a capture is never essential to the running application.
    fn capture_injected(&mut self, png: bool) {
        let kind = if png {
            CaptureKind::Png
        } else {
            CaptureKind::Ansi
        };
        if self.run_capture_hook(kind) {
            return;
        }
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let (name, result) = if png {
            #[cfg(not(feature = "screenshot"))]
            {
                log::debug!(
                    "Remote input: PNG screenshots are not built in (the `screenshot` feature is off)"
                );
                return;
            }
            #[cfg(feature = "screenshot")]
            {
                let name = format!("screenshot-{stamp}.png");
                let r = self.save_screenshot_png(&name);
                (name, r)
            }
        } else {
            let name = format!("screen-{stamp}.ans");
            let r = self.dump_screen(&name);
            (name, r)
        };
        match result {
            Ok(()) => log::info!("Remote input: capture saved to {name}"),
            Err(e) => log::warn!("Remote input: capture failed: {e}"),
        }
    }

    /// Read an event (blocking).
    pub fn read_event(&mut self) -> io::Result<Event> {
        loop {
            if let Some(event) = self.poll_event(Duration::from_secs(60))? {
                return Ok(event);
            }
        }
    }

    /// Query the pixel size of a single character cell ("the current font").
    ///
    /// Returns `(cell_width_px, cell_height_px)` derived from the terminal's
    /// reported window size, or `None` if the terminal does not report pixel
    /// dimensions. This is used to render screenshots at the same resolution
    /// the font is actually displayed at.
    #[cfg(feature = "native")]
    pub fn query_font_pixel_size() -> Option<(u16, u16)> {
        use crossterm::terminal::window_size;

        if let Ok(ws) = window_size() {
            if ws.columns > 0 && ws.rows > 0 && ws.width > 0 && ws.height > 0 {
                return Some((ws.width / ws.columns, ws.height / ws.rows));
            }
        }
        None
    }

    /// Without `native` there is no terminal to query pixel sizes from.
    #[cfg(not(feature = "native"))]
    pub fn query_font_pixel_size() -> Option<(u16, u16)> {
        None
    }

    /// Render the current screen buffer to a PNG file.
    ///
    /// The image is built from the embedded 8x16 bitmap font using an *integer*
    /// magnification, so glyphs stay crisp and keep the font's proportions. The
    /// scale is derived from the current font cell height reported by the
    /// terminal (so a larger on-screen font yields a larger image); it falls
    /// back to 1x when the terminal does not report pixel sizes. See
    /// [`crate::core::screenshot`] for rendering details.
    ///
    /// Needs the `screenshot` feature (on by default).
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be created or written.
    #[cfg(feature = "screenshot")]
    pub fn save_screenshot_png(&self, path: &str) -> io::Result<()> {
        use crate::core::screenshot::{self, GLYPH_HEIGHT};
        // Pick the integer scale whose glyph height is closest to the real cell
        // height (rounding), clamped to a sane range.
        let scale = match Self::query_font_pixel_size() {
            Some((_, ch)) if ch > 0 => {
                ((ch as usize + GLYPH_HEIGHT / 2) / GLYPH_HEIGHT).clamp(1, 8)
            }
            _ => 1,
        };
        screenshot::render_to_png(
            &self.buffer,
            self.width as usize,
            self.height as usize,
            scale,
            std::path::Path::new(path),
        )
    }

    /// Dump the entire screen buffer to an ANSI text file for debugging.
    pub fn dump_screen(&self, path: &str) -> io::Result<()> {
        ansi_dump::dump_buffer_to_file(
            &self.buffer,
            self.width as usize,
            self.height as usize,
            path,
        )
    }

    /// Dump a rectangular region of the screen to an ANSI text file.
    pub fn dump_region(
        &self,
        x: u16,
        y: u16,
        width: u16,
        height: u16,
        path: &str,
    ) -> io::Result<()> {
        let mut file = std::fs::File::create(path)?;
        ansi_dump::dump_buffer_region(
            &mut file,
            &self.buffer,
            x as usize,
            y as usize,
            width as usize,
            height as usize,
        )
    }

    /// Get a reference to the internal buffer for custom dumping.
    pub fn buffer(&self) -> &[Vec<Cell>] {
        &self.buffer
    }

    /// Flash the screen by inverting all colors briefly.
    pub fn flash(&mut self) -> io::Result<()> {
        use std::thread;

        // Save current buffer
        let saved_buffer = self.buffer.clone();

        // Invert all colors
        for row in &mut self.buffer {
            for cell in row {
                // Swap foreground and background colors
                std::mem::swap(&mut cell.attr.fg, &mut cell.attr.bg);
            }
        }

        // Flush inverted screen
        self.flush()?;

        // Wait briefly (50ms)
        thread::sleep(Duration::from_millis(50));

        // Restore original buffer
        self.buffer = saved_buffer;

        // Flush restored screen
        self.flush()?;

        Ok(())
    }

    /// Emit a terminal beep (bell) sound.
    pub fn beep(&mut self) -> io::Result<()> {
        self.backend.bell()
    }

    /// Get terminal capabilities.
    pub fn capabilities(&self) -> Capabilities {
        self.backend.capabilities()
    }

    /// Send bytes straight to the terminal, bypassing the cell buffer, and
    /// flush. For protocols drawn outside the cells, such as the Kitty
    /// graphics protocol (see the `tv-extensions` crate).
    ///
    /// Such bytes usually move the terminal's cursor, so a shown cursor is
    /// put back where the last [`flush`](Self::flush) left it. A cursor
    /// asked for since then still waits for the next flush, which sends it
    /// after that frame's cells.
    ///
    /// # Errors
    ///
    /// Returns an error if the backend cannot write or flush.
    pub fn write_raw(&mut self, data: &[u8]) -> io::Result<()> {
        self.backend.write_raw(data)?;
        if let Some((x, y)) = self.shown_cursor {
            self.backend.show_cursor(x, y)?;
        }
        self.backend.flush()
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A backend that keeps every byte the terminal writes, so a test can
    /// see what the diff actually emitted.
    struct RecordingBackend {
        written: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    }

    impl Backend for RecordingBackend {
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
        fn init(&mut self) -> io::Result<()> {
            Ok(())
        }
        fn cleanup(&mut self) -> io::Result<()> {
            Ok(())
        }
        fn size(&self) -> io::Result<(u16, u16)> {
            Ok((4, 1))
        }
        fn poll_event(&mut self, _timeout: std::time::Duration) -> io::Result<Option<Event>> {
            Ok(None)
        }
        fn write_raw(&mut self, data: &[u8]) -> io::Result<()> {
            self.written
                .lock()
                .expect("no test holds this lock")
                .extend_from_slice(data);
            Ok(())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
        fn show_cursor(&mut self, _x: u16, _y: u16) -> io::Result<()> {
            Ok(())
        }
        fn hide_cursor(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// The first flush must paint the screen even where a view drew spaces
    /// in the attribute the empty cell happens to use (`LightGray` on Black,
    /// `0x07`). Before the diff buffer was seeded with a cell that matches
    /// nothing, those cells compared equal and were dropped, leaving the
    /// host terminal's own background showing through.
    #[test]
    fn the_first_flush_paints_light_gray_spaces() {
        let written = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut terminal = Terminal::with_backend(Box::new(RecordingBackend {
            written: std::sync::Arc::clone(&written),
        }))
        .expect("the recording backend never fails to initialise");

        let cells = vec![Cell::new(' ', Attr::from_u8(0x07)); 4];
        terminal.write_line(0, 0, &cells);
        terminal.flush().expect("flush writes to the recorder");

        let output =
            String::from_utf8(written.lock().expect("lock").clone()).expect("utf-8 output");
        assert!(
            output.contains("    "),
            "the four spaces should have been emitted: {output:?}"
        );
    }

    #[test]
    fn an_unchanged_screen_emits_nothing_on_the_second_flush() {
        let written = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut terminal = Terminal::with_backend(Box::new(RecordingBackend {
            written: std::sync::Arc::clone(&written),
        }))
        .expect("the recording backend never fails to initialise");

        terminal.flush().expect("first flush");
        written.lock().expect("lock").clear();
        terminal.flush().expect("second flush");
        assert!(
            written.lock().expect("lock").is_empty(),
            "nothing changed, so nothing is resent"
        );
    }

    #[test]
    fn test_attr_to_sgr_bold_and_reset() {
        use crate::core::palette::{Attr, TvColor};
        let bold = Attr::new(TvColor::White, TvColor::Black).bold();
        let plain = Attr::new(TvColor::White, TvColor::Black);

        let s = attr_to_sgr(bold);
        assert!(
            s.starts_with("\x1b[0;38;2;"),
            "leading reset + truecolor fg"
        );
        assert!(s.contains(";48;2;"), "truecolor bg present");
        assert!(s.ends_with(";1m"), "bold code appended: {s:?}");

        // Plain attr emits no style codes, but still carries the leading reset so a
        // previous run's style does not bleed into it.
        let p = attr_to_sgr(plain);
        assert!(p.starts_with("\x1b[0;38;2;"));
        assert!(p.ends_with('m'));
        assert!(!p.ends_with(";1m"), "no bold code for plain attr: {p:?}");
    }

    #[test]
    fn test_attr_to_sgr_multiple_styles_ordered() {
        use crate::core::palette::{Attr, Style, TvColor};
        let a =
            Attr::new(TvColor::White, TvColor::Blue).with_style(Style::ITALIC | Style::UNDERLINE);
        let s = attr_to_sgr(a);
        // italic(3) before underline(4), and no other style codes present.
        assert!(
            s.ends_with(";3;4m"),
            "style codes emitted in canonical order: {s:?}"
        );
    }

    // ---- timed events are served by poll_event once due ----

    #[test]
    fn poll_event_serves_a_timed_event_once_due() {
        use crate::core::timed_event;
        timed_event::clear();
        let mut t = crate::test_util::test_terminal(20, 10);
        let started = std::time::Instant::now();
        timed_event::post_after(Event::command(7), Duration::from_millis(30));
        let mut got = None;
        while got.is_none() && started.elapsed() < Duration::from_secs(2) {
            got = t.poll_event(Duration::from_millis(5)).unwrap();
        }
        assert_eq!(got.map(|e| e.command), Some(7));
        assert!(
            started.elapsed() >= Duration::from_millis(30),
            "not before due"
        );
        assert!(timed_event::next_due().is_none());
    }

    // ---- origin stack: local coordinates are translated by the owners' origins ----

    use crate::test_util::test_terminal;

    fn cell(ch: char) -> Cell {
        Cell::new(ch, Attr::from_u8(0x07))
    }

    #[test]
    fn origin_stack_accumulates_and_pops() {
        let mut t = test_terminal(20, 10);
        t.push_origin(Point::new(2, 3));
        t.push_origin(Point::new(4, 5));
        t.write_cell(0, 0, cell('a'));
        t.pop_origin();
        t.write_cell(0, 0, cell('b'));
        t.pop_origin();
        t.write_cell(0, 0, cell('c'));
        assert_eq!(t.read_cell(6, 8).unwrap().ch, 'a');
        assert_eq!(t.read_cell(2, 3).unwrap().ch, 'b');
        assert_eq!(t.read_cell(0, 0).unwrap().ch, 'c');
    }

    #[test]
    fn write_line_is_translated_by_the_origin() {
        let mut t = test_terminal(20, 10);
        t.push_origin(Point::new(5, 1));
        t.write_line(1, 2, &[cell('x'), cell('y')]);
        t.pop_origin();
        assert_eq!(t.read_cell(6, 3).unwrap().ch, 'x');
        assert_eq!(t.read_cell(7, 3).unwrap().ch, 'y');
    }

    #[test]
    fn negative_local_coordinates_that_land_off_screen_are_dropped() {
        let mut t = test_terminal(20, 10);
        t.push_origin(Point::new(2, 0));
        t.write_cell(-3, 0, cell('a'));
        t.write_line(-3, 0, &[cell('p'), cell('q')]);
        t.pop_origin();
        // 'a' and 'p' land at screen column -1 and are dropped; 'q' lands at 0.
        assert_eq!(t.read_cell(0, 0).unwrap().ch, 'q');
        assert_eq!(t.read_cell(1, 0).unwrap().ch, ' ');
    }

    #[test]
    fn clip_pushed_under_an_origin_is_stored_translated() {
        let mut t = test_terminal(20, 10);
        t.push_origin(Point::new(10, 0));
        t.push_clip(Rect::new(0, 0, 2, 1));
        t.write_cell(1, 0, cell('a'));
        t.write_cell(2, 0, cell('b'));
        t.pop_clip();
        t.pop_origin();
        assert_eq!(t.read_cell(11, 0).unwrap().ch, 'a');
        assert_eq!(t.read_cell(12, 0).unwrap().ch, ' ');
    }

    #[test]
    fn read_cell_is_translated_by_the_origin() {
        let mut t = test_terminal(20, 10);
        t.write_cell(7, 4, cell('z'));
        t.push_origin(Point::new(7, 4));
        assert_eq!(t.read_cell(0, 0).unwrap().ch, 'z');
        assert!(t.read_cell(-8, 0).is_none());
    }

    #[test]
    fn show_cursor_is_translated_by_the_origin() {
        let backend = crate::test_util::TestBackend::new(20, 10);
        let cursor = backend.cursor_handle();
        let mut t = Terminal::with_backend(Box::new(backend)).unwrap();
        t.push_origin(Point::new(3, 2));
        t.show_cursor(1, 1).unwrap();
        t.flush().unwrap();
        assert_eq!(*cursor.lock().unwrap(), Some((4, 3)));
    }

    /// Re-entering the screen after a suspend hides the real cursor, even
    /// when no cell needs rewriting; the next flush must show it again.
    #[test]
    fn a_flush_after_resume_shows_the_cursor_again() {
        let backend = crate::test_util::TestBackend::new(20, 10);
        let cursor = backend.cursor_handle();
        let mut t = Terminal::with_backend(Box::new(backend)).unwrap();
        t.show_cursor(3, 2).unwrap();
        t.flush().unwrap();
        t.suspend().unwrap();
        t.resume().unwrap();
        *cursor.lock().unwrap() = None; // what the real terminal now shows
        t.flush().unwrap();
        assert_eq!(*cursor.lock().unwrap(), Some((3, 2)));
    }

    #[test]
    fn injected_events_arrive_in_order_from_any_sender() {
        use crate::core::event::KB_ENTER;
        let mut t = crate::test_util::test_terminal(20, 10);
        let first = t.event_injector();
        let second = t.event_injector();
        std::thread::spawn(move || first.send(Event::keyboard(KB_ENTER)).unwrap())
            .join()
            .unwrap();
        second.send(Event::command(1234)).unwrap();

        let a = t.poll_event(std::time::Duration::ZERO).unwrap().unwrap();
        let b = t.poll_event(std::time::Duration::ZERO).unwrap().unwrap();
        assert_eq!(a.key_code, KB_ENTER);
        assert_eq!(b.command, 1234);
        assert!(t.poll_event(std::time::Duration::ZERO).unwrap().is_none());
    }

    #[test]
    fn without_a_hook_run_capture_hook_reports_false() {
        let mut t = crate::test_util::test_terminal(20, 10);
        assert!(!t.run_capture_hook(CaptureKind::Png));
    }

    /// A command event whose `key_code` field happens to collide with
    /// `KB_F12` (fields are independent; nothing stops a caller from
    /// constructing one) must not be swallowed as a capture chord — only an
    /// actual keyboard event triggers the capture interception.
    #[test]
    fn a_command_event_with_a_colliding_key_code_is_not_swallowed() {
        use crate::core::event::KB_F12;

        let mut t = crate::test_util::test_terminal(20, 10);
        let tx = t.event_injector();
        let mut cmd_event = Event::command(1234);
        cmd_event.key_code = KB_F12;
        tx.send(cmd_event).unwrap();

        let polled = t
            .poll_event(std::time::Duration::ZERO)
            .unwrap()
            .expect("the command event should be returned, not swallowed");
        assert_eq!(polled.what, crate::core::event::EventType::Command);
        assert_eq!(polled.command, 1234);
    }

    #[test]
    fn injected_capture_chords_go_to_the_hook() {
        use crate::core::event::{KB_CTRL_F12, KB_F12};
        use std::sync::{Arc, Mutex};

        let mut t = crate::test_util::test_terminal(20, 10);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        t.set_capture_hook(Box::new(move |kind, term| {
            log.lock().unwrap().push((kind, term.size()));
        }));
        let tx = t.event_injector();
        tx.send(Event::keyboard(KB_CTRL_F12)).unwrap();
        tx.send(Event::keyboard(KB_F12)).unwrap();

        assert!(t.poll_event(std::time::Duration::ZERO).unwrap().is_none());
        assert!(t.poll_event(std::time::Duration::ZERO).unwrap().is_none());
        assert_eq!(
            *seen.lock().unwrap(),
            vec![(CaptureKind::Png, (20, 10)), (CaptureKind::Ansi, (20, 10))]
        );
        assert!(t.clear_capture_hook().is_some());
        assert!(!t.run_capture_hook(CaptureKind::Png));
    }

    /// `Terminal` must stay `Send` so it can move across threads (e.g. be
    /// owned by an `Application` constructed on one thread and run on
    /// another). The capture hook's `+ Send` bound is what makes this hold.
    #[test]
    fn terminal_is_send() {
        fn assert_send<T: Send>() {}
        assert_send::<Terminal>();
    }

    #[test]
    fn write_raw_reaches_the_backend_unchanged() {
        let written = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut terminal = Terminal::with_backend(Box::new(RecordingBackend {
            written: std::sync::Arc::clone(&written),
        }))
        .unwrap();
        written.lock().unwrap().clear();
        terminal.write_raw(b"\x1b_Ga=d\x1b\\").unwrap();
        assert_eq!(&*written.lock().unwrap(), b"\x1b_Ga=d\x1b\\");
    }

    #[test]
    fn input_parser_stays_public_for_downstream_backends() {
        let mut parser = InputParser::new();
        let events = parser.parse(b"a");
        assert_eq!(events.len(), 1);
    }

    fn key() -> Event {
        Event::keyboard(crate::core::event::KB_DOWN)
    }

    #[test]
    fn the_first_input_after_a_pause_sends_the_whole_screen() {
        use crate::core::event::{EventType, MB_LEFT_BUTTON};

        let written = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut terminal = Terminal::with_backend(Box::new(RecordingBackend {
            written: std::sync::Arc::clone(&written),
        }))
        .expect("the recording backend never fails to initialise");
        let start = Instant::now();
        let resent = |terminal: &mut Terminal, event: &Event, millis: u64| {
            terminal.flush().expect("flush");
            written.lock().expect("lock").clear();
            terminal.note_input(event, start + Duration::from_millis(millis));
            terminal.flush().expect("flush");
            !written.lock().expect("lock").is_empty()
        };
        let mouse = |what| Event::mouse(what, Point::new(0, 0), MB_LEFT_BUTTON, false);

        assert!(!resent(&mut terminal, &key(), 0), "off by default");
        terminal.set_redraw_after_pause(Some(Duration::from_secs(1)));
        assert!(resent(&mut terminal, &key(), 100), "the first input");
        assert!(!resent(&mut terminal, &key(), 900));
        assert!(
            !resent(&mut terminal, &key(), 1800),
            "counted from the last"
        );
        assert!(resent(&mut terminal, &key(), 2800));
        assert!(!resent(&mut terminal, &mouse(EventType::MouseMove), 9000));
        assert!(resent(&mut terminal, &mouse(EventType::MouseDown), 9001));
        terminal.set_redraw_after_pause(None);
        assert!(!resent(&mut terminal, &key(), 20_000));
    }

    #[test]
    fn a_polled_event_counts_as_input() {
        let written = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut terminal = Terminal::with_backend(Box::new(RecordingBackend {
            written: std::sync::Arc::clone(&written),
        }))
        .expect("the recording backend never fails to initialise");
        terminal.set_redraw_after_pause(Some(Duration::from_secs(1)));
        terminal.flush().expect("flush");
        written.lock().expect("lock").clear();
        terminal.event_injector().send(key()).expect("queued");
        let event = terminal.poll_event(Duration::ZERO).expect("poll");
        assert!(event.is_some());
        terminal.flush().expect("flush");
        assert!(!written.lock().expect("lock").is_empty());
    }
}

#[cfg(kani)]
mod verification {
    use super::*;

    fn effective_clip(stack: &[Rect]) -> Option<Rect> {
        if stack.is_empty() {
            None
        } else {
            let mut result = stack[0];
            for clip in &stack[1..] {
                result = result.intersect(clip);
            }
            Some(result)
        }
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn proof_clip_stack_is_monotonic_and_restores_on_pop() {
        let r0 = Rect::new(kani::any(), kani::any(), kani::any(), kani::any());
        let r1 = Rect::new(kani::any(), kani::any(), kani::any(), kani::any());
        let r2 = Rect::new(kani::any(), kani::any(), kani::any(), kani::any());
        kani::assume(!r0.is_empty() && !r1.is_empty() && !r2.is_empty());

        let stack1 = [r0];
        let stack2 = [r0, r1];
        let stack3 = [r0, r1, r2];

        let c1 = effective_clip(&stack1).unwrap();
        let c2 = effective_clip(&stack2).unwrap();
        let c3 = effective_clip(&stack3).unwrap();

        let p = Point::new(kani::any(), kani::any());
        // Monotonicity: pushing a clip never expands the visible region
        if !c2.is_empty() && c2.contains(p) {
            assert!(c1.contains(p));
        }
        if !c3.is_empty() && c3.contains(p) {
            assert!(c2.contains(p));
            assert!(c1.contains(p));
        }
        // Pop restores exact previous clip
        assert_eq!(effective_clip(&stack3[..2]), Some(c2));
        assert_eq!(effective_clip(&stack3[..1]), Some(c1));
        assert_eq!(effective_clip(&stack3[..0]), None);
    }
}
