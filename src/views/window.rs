// (C) 2025 - Enzo Lombardi

//! Window view - draggable, resizable window with frame and shadow.

use super::frame::Frame;
use super::group::{Group, GroupLike};
use super::view::{View, ViewCore};
use crate::core::command::{CM_CANCEL, CM_CLOSE};
use crate::core::event::{Event, EventType};
use crate::core::geometry::{Point, Rect};
use crate::core::state::Options;
use crate::core::state::{Grow, State, shadow_size};
use crate::terminal::Terminal;

pub struct Window {
    core: ViewCore,
    frame: Frame,
    interior: Group,
    /// Direct children of window (positioned relative to window frame, not interior)
    /// Used for scrollbars and other frame-relative elements
    frame_children: Vec<Box<dyn View>>,
    /// Parallel to `frame_children`: true for a child that is hidden, which
    /// is neither drawn nor given events (Borland: a view without
    /// `sfVisible`).
    frame_hidden: Vec<bool>,
    /// Frame child that took a `MouseDown` and keeps getting the mouse until
    /// the button is released (a scroll bar thumb drag leaves its bounds)
    frame_capture: Option<usize>,
    /// Drag start position (relative to mouse when drag started)
    drag_offset: Option<Point>,
    /// Resize start size (size when resize drag started)
    resize_start_size: Option<Point>,
    /// Minimum window size (matches Borland's minWinSize)
    min_size: Point,
    /// Window number for Alt+1..9 selection (Borland: `TWindow::number`;
    /// None = wnNoNumber)
    number: Option<u8>,
    /// Saved bounds while keyboard move/resize mode is active (Borland:
    /// cmResize -> dragView; Esc restores these bounds)
    keyboard_resize_saved: Option<Rect>,
    /// Saved bounds for zoom/restore (matches Borland's zoomRect)
    zoom_rect: Rect,
    /// Previous bounds (for calculating union rect for redrawing)
    /// Matches Borland: `TView::locate()` calculates union of old and new bounds
    prev_bounds: Option<Rect>,
    /// Palette type (Dialog vs `EditorWindow` window)
    palette_type: WindowPaletteType,
    /// Custom palette override — applied to both Window and Frame.
    custom_palette: Option<Vec<u8>>,
    /// Explicit drag limits (for modal dialogs not added to desktop)
    /// Used when owner is None but we still want to constrain dragging
    explicit_drag_limits: Option<Rect>,
    /// When true (default), a non-modal `CM_CLOSE` makes the window mark
    /// itself `State::CLOSED` + clear the event, so the next
    /// `Desktop::remove_closed_windows()` sweep removes it. Set to `false`
    /// for windows whose owner needs to intercept the close (e.g. an editor
    /// that wants to prompt "save changes?" first); in that case `CM_CLOSE`
    /// bubbles up uncleared and the owner is responsible for both the
    /// validation and the eventual `set_state(State::CLOSED)`.
    auto_close: bool,
}

#[derive(Clone, Copy)]
pub enum WindowPaletteType {
    Blue,   // Uses CP_BLUE_WINDOW
    Cyan,   // Uses CP_CYAN_WINDOW
    Gray,   // Uses CP_GRAY_WINDOW
    Dialog, // Uses CP_GRAY_DIALOG
}

impl Window {
    /// The window's own `ViewCore`; `impl_view_for_window!` routes
    /// `View::core` here for every window-shaped type.
    pub fn view_core(&self) -> &ViewCore {
        &self.core
    }

    pub fn view_core_mut(&mut self) -> &mut ViewCore {
        &mut self.core
    }

    /// Create a new `TWindow` with blue palette (default Borland `TWindow` behavior)
    /// Matches Borland: `TWindow` constructor sets palette(wpBlueWindow)
    /// For `TDialog` (gray palette), use `new_for_dialog()` instead
    pub fn new(bounds: Rect, title: &str) -> Self {
        Self::new_with_palette(
            bounds,
            title,
            super::frame::FramePaletteType::EditorWindow,
            WindowPaletteType::Blue,
            true, // resizable
        )
    }

    /// Create a window for `TDialog` with gray palette
    /// Matches Borland: `TDialog` overrides `TWindow` palette to use cpGrayDialog
    ///
    /// The palette a `Dialog` draws with is chosen by `Dialog::get_palette`,
    /// which `window_draw` reaches through late binding; the
    /// `WindowPaletteType::Dialog` set here only matters for a bare `Window`
    /// built with this variant through `WindowBuilder`.
    pub(crate) fn new_for_dialog(bounds: Rect, title: &str) -> Self {
        Self::new_with_palette(
            bounds,
            title,
            super::frame::FramePaletteType::Dialog,
            WindowPaletteType::Dialog,
            false, // not resizable (TDialog doesn't have wfGrow)
        )
    }

    /// Create a window for `THelpWindow` with cyan palette
    /// Matches Borland: `THelpWindow` uses cyan help window palette (cHelpWindow)
    pub fn new_for_help(bounds: Rect, title: &str) -> Self {
        Self::new_with_palette(
            bounds,
            title,
            super::frame::FramePaletteType::HelpWindow,
            WindowPaletteType::Cyan,
            true, // help windows are resizable
        )
    }

    /// Create a window with a specific palette type.
    /// This allows users to create Gray, Cyan, or Blue windows without
    /// being constrained to the preset constructors.
    pub fn new_with_type(bounds: Rect, title: &str, palette_type: WindowPaletteType) -> Self {
        let (frame_palette, resizable) = match palette_type {
            WindowPaletteType::Blue => (super::frame::FramePaletteType::EditorWindow, true),
            WindowPaletteType::Cyan => (super::frame::FramePaletteType::HelpWindow, true),
            WindowPaletteType::Gray => (super::frame::FramePaletteType::Dialog, true),
            WindowPaletteType::Dialog => (super::frame::FramePaletteType::Dialog, false),
        };
        Self::new_with_palette(bounds, title, frame_palette, palette_type, resizable)
    }

    fn new_with_palette(
        bounds: Rect,
        title: &str,
        frame_palette: super::frame::FramePaletteType,
        window_palette: WindowPaletteType,
        resizable: bool,
    ) -> Self {
        // Frame and interior live in the window's own space: the frame fills
        // the extent, the interior is inset by one for the frame.
        let extent = Rect::new(0, 0, bounds.width(), bounds.height());
        let frame = Frame::with_palette(extent, title, frame_palette, resizable);
        let mut interior_bounds = extent;
        interior_bounds.grow(-1, -1);
        // Don't use background - the Frame fills the interior space (matching Borland)
        let interior = Group::new(interior_bounds);

        Self {
            core: ViewCore {
                bounds,
                state: State::SHADOW, // Windows have shadows by default
                options: Options::SELECTABLE | Options::TOP_SELECT | Options::TILEABLE, // Matches Borland: TWindow/TEditWindow flags
                palette_chain: None,
                // Grow mode flags (Borland: `TWindow::growMode`), controlling how this
                // window's bounds move when its owner (the Desktop) is resized.
                //
                // Borland's `TWindow` constructor sets `growMode = gfGrowAll`, but this
                // crate's resize cascade (`Group::set_bounds`) gives `gfGrowAll`
                // (all four `GF_GROW_*` bits) a literal "translate by the full size
                // delta, keep the same size" meaning — see the `gfGrowAll` case in
                // `Group`'s own `test_grow_modes_on_resize` — which is right for a
                // widget pinned to the far corner (e.g. a resize handle) but does
                // nothing to fix a full-size window being clipped at the new screen
                // edge; it would just slide the window away from the corner it was
                // already filling. The default here is deliberately
                // `Grow::HI_X | Grow::HI_Y` instead: the window's top-left corner
                // stays put and its bottom-right edge follows the desktop's growth,
                // i.e. the window actually stretches to fill the new space, which is
                // the resizing behaviour the bug report asked for. Use
                // `set_grow_mode()` to opt out (e.g. `0` for a fixed window, or
                // `Grow::ALL` for corner-tracking).
                grow_mode: crate::core::state::Grow::HI_X | crate::core::state::Grow::HI_Y,
            },
            frame,
            interior,
            frame_children: Vec::new(),
            frame_hidden: Vec::new(),
            frame_capture: None,
            drag_offset: None,
            resize_start_size: None,
            min_size: Point::new(16, 6),
            number: None,
            keyboard_resize_saved: None, // Minimum size: 16 wide, 6 tall (matches Borland's minWinSize)
            zoom_rect: bounds,           // Initialize to current bounds
            prev_bounds: None,
            palette_type: window_palette,
            custom_palette: None,
            explicit_drag_limits: None,
            auto_close: true,
        }
    }

    /// Set a custom palette override for this window.
    /// The palette maps logical color indices (1-8 for windows, 1-32 for dialogs)
    /// to app palette positions. The Frame and all children inherit this palette
    /// through the owner chain — no separate Frame palette needed.
    pub fn set_custom_palette(&mut self, palette: Vec<u8>) {
        self.custom_palette = Some(palette);
    }

    /// Add a child positioned relative to the window frame (not interior)
    /// Used for scrollbars and other frame-edge elements
    /// Matches Borland: `TWindow` is a `TGroup`, all children use window-relative coords
    pub fn add_frame_child(&mut self, view: Box<dyn View>) -> usize {
        // Bounds are window-relative and stay so; the palette chain is set up
        // during draw.
        self.frame_children.push(view);
        self.frame_hidden.push(false);
        self.frame_children.len() - 1
    }

    /// Show or hide a frame child: a hidden one is neither drawn nor given
    /// mouse events or broadcasts, so a scroll bar a window leaves off takes
    /// no clicks. Matches Borland: `TView::show` / `hide` (`sfVisible`).
    pub(crate) fn set_frame_child_visible(&mut self, index: usize, visible: bool) {
        if let Some(hidden) = self.frame_hidden.get_mut(index) {
            *hidden = !visible;
            if !visible && self.frame_capture == Some(index) {
                self.frame_capture = None;
            }
        }
    }

    fn frame_child_visible(&self, index: usize) -> bool {
        !self.frame_hidden.get(index).copied().unwrap_or(false)
    }

    /// Route a mouse event to the frame child under it, or to the child that
    /// captured the mouse. Returns true when the event was handled and the
    /// window should stop. Positions are window-local on entry and on exit.
    ///
    /// Matches Borland: `TGroup::handleEvent` sends positional events to the
    /// child under the pointer; a held button keeps its target (`dragView`
    /// style capture) so a thumb drag survives leaving the bar.
    fn frame_children_take_event(&mut self, event: &mut Event) -> bool {
        if !matches!(
            event.what,
            EventType::MouseDown
                | EventType::MouseUp
                | EventType::MouseMove
                | EventType::MouseAuto
                | EventType::MouseWheelUp
                | EventType::MouseWheelDown
        ) || self.drag_offset.is_some()
            || self.resize_start_size.is_some()
        {
            return false;
        }
        let pos = event.mouse.pos;
        // The window is only sent a release or a move that happens outside it
        // while it drags or resizes, so a capture can outlive its button.
        // A press always starts fresh; a move with no button held means the
        // release was lost, so the captured child is told to let go.
        if event.what == EventType::MouseDown {
            self.frame_capture = None;
        } else if event.what == EventType::MouseMove && event.mouse.buttons == 0 {
            if let Some(i) = self.frame_capture.take() {
                if let Some(child) = self.frame_children.get_mut(i) {
                    let mut up = Event::nothing();
                    up.what = EventType::MouseUp;
                    up.mouse.pos = pos;
                    let origin = child.bounds().a;
                    up.mouse.pos.x -= origin.x;
                    up.mouse.pos.y -= origin.y;
                    child.handle_event(&mut up);
                }
            }
        }
        let target = match self.frame_capture {
            Some(i) if i < self.frame_children.len() => Some(i),
            _ => (0..self.frame_children.len()).rev().find(|&i| {
                self.frame_child_visible(i) && self.frame_children[i].bounds().contains(pos)
            }),
        };
        let Some(index) = target else {
            return false;
        };
        let what = event.what;
        let child = &mut self.frame_children[index];
        let origin = child.bounds().a;
        event.mouse.pos.x -= origin.x;
        event.mouse.pos.y -= origin.y;
        child.handle_event(event);
        event.mouse.pos = pos;
        match what {
            EventType::MouseDown if event.what == EventType::Nothing => {
                self.frame_capture = Some(index);
            }
            EventType::MouseUp => self.frame_capture = None,
            _ => {}
        }
        event.what == EventType::Nothing
    }

    /// Update a frame child's bounds (for use by subclasses during resize)
    pub fn update_frame_child(&mut self, index: usize, bounds: Rect) {
        if let Some(child) = self.frame_children.get_mut(index) {
            child.set_bounds(bounds);
        }
    }

    /// Get mutable access to a frame child by index (for conditional drawing)
    pub fn get_frame_child_mut(&mut self, index: usize) -> Option<&mut Box<dyn View>> {
        self.frame_children.get_mut(index)
    }

    /// Get access to the frame (for subclasses to draw manually)
    pub(crate) fn frame_mut(&mut self) -> &mut Frame {
        &mut self.frame
    }

    /// Get access to the interior (for subclasses to draw manually)
    pub(crate) fn interior_mut(&mut self) -> &mut Group {
        &mut self.interior
    }

    /// Set the window title
    /// Matches Borland: `TWindow` allows title mutation via `setTitle()`
    /// The frame will be redrawn on the next `draw()` call
    pub fn set_title(&mut self, title: &str) {
        self.frame.set_title(title);
    }

    /// Enable the commands this window answers while it is the selected
    /// window: `CM_NEXT`, `CM_PREV` and `CM_RESIZE` (every window can be
    /// moved), `CM_CLOSE` when the window can close and `CM_ZOOM` when it can
    /// zoom.
    ///
    /// Matches Borland: `TWindow::setState(sfSelected)` ->
    /// enableCommands(windowCommands), with the set built from the window's
    /// flags. Called when the window gains selection; see
    /// [`disable_window_commands`](Self::disable_window_commands).
    pub fn enable_window_commands(&self) {
        use crate::core::command::{CM_NEXT, CM_PREV, CM_RESIZE, CM_ZOOM};
        use crate::core::command_set::{disable_command, enable_command};
        for cmd in [CM_NEXT, CM_PREV, CM_RESIZE] {
            enable_command(cmd);
        }
        if self.frame.is_closeable() {
            enable_command(CM_CLOSE);
        } else {
            disable_command(CM_CLOSE);
        }
        if self.frame.is_zoomable() {
            enable_command(CM_ZOOM);
        } else {
            disable_command(CM_ZOOM);
        }
    }

    /// Disable the window commands, as a window does when it loses
    /// selection (Borland: `TWindow::setState` -> disableCommands).
    pub fn disable_window_commands() {
        use crate::core::command::{CM_NEXT, CM_PREV, CM_RESIZE, CM_ZOOM};
        for cmd in [CM_NEXT, CM_PREV, CM_RESIZE, CM_CLOSE, CM_ZOOM] {
            crate::core::command_set::disable_command(cmd);
        }
    }

    /// Set whether the window is resizable.
    /// Resizable windows show single-line bottom corners and a resize handle.
    /// Show or hide the frame's zoom icon (Borland: wfZoom).
    pub fn set_zoomable(&mut self, zoomable: bool) {
        self.frame.set_zoomable(zoomable);
    }

    /// Whether the window can be closed (Borland: `wfClose`): it shows the
    /// close icon, `CM_CLOSE` is enabled while it is selected, and it answers
    /// `CM_CLOSE`. A window that cannot close ignores `CM_CLOSE` (Alt+F3, a
    /// menu item or the status line), and so does a modal one: Esc still
    /// cancels it.
    pub fn set_closeable(&mut self, closeable: bool) {
        self.frame.set_closeable(closeable);
    }

    /// Whether the window fills the extent a zoom would take it to.
    ///
    /// Derived from the current bounds, so it is right however the window came
    /// to its size: a zoom, a tile, a cascade, or a drag of the resize corner.
    pub fn is_zoomed(&self) -> bool {
        self.frame.is_zoomed()
    }

    pub fn set_resizable(&mut self, resizable: bool) {
        self.frame.set_resizable(resizable);
    }

    /// Control whether the window self-closes on a non-modal `CM_CLOSE`.
    ///
    /// Default is `true`: clicking the frame's close button marks the window
    /// `State::CLOSED` and clears the event, so the next
    /// [`Desktop::remove_closed_windows`](crate::views::desktop::Desktop::remove_closed_windows) sweep removes it. Mirrors Borland's
    /// `TWindow::close()` flow with a trivial `valid()` (auto-accept).
    ///
    /// Set to `false` for windows whose owner needs to intercept the close —
    /// e.g. an editor that prompts "save changes?" before destroying the
    /// buffer. With auto-close off, `CM_CLOSE` bubbles up uncleared and the
    /// owner is responsible for both validation and the eventual
    /// `set_state(State::CLOSED)`. Modal windows ignore this flag (they always
    /// `end_modal(CM_CANCEL)` on `CM_CLOSE`).
    pub fn set_auto_close(&mut self, auto_close: bool) {
        self.auto_close = auto_close;
    }

    /// Set minimum window size (matches Borland: minWinSize)
    /// Prevents window from being resized smaller than these dimensions
    pub fn set_min_size(&mut self, min_size: Point) {
        self.min_size = min_size;
    }

    /// Get size limits for this window
    /// Matches Borland: `TWindow::sizeLimits(TPoint` &min, `TPoint` &max)
    /// Returns (min, max) where max is typically the desktop size
    pub fn size_limits(&self) -> (Point, Point) {
        // Max size would typically be the desktop/owner size
        // For now, return a large max (similar to Borland's INT_MAX approach)
        let max = Point::new(999, 999);
        (self.min_size, max)
    }

    /// Get drag limits from parent bounds or explicit limits
    /// Matches Borland: `TFrame::dragWindow()` gets limits = `owner->owner->getExtent()`
    /// Returns parent bounds if set, otherwise unrestricted
    fn get_drag_limits(&self) -> Rect {
        if let Some(limits) = self.explicit_drag_limits {
            limits
        } else {
            // No parent bounds set - unrestricted movement
            Rect::new(-999, -999, 9999, 9999)
        }
    }

    /// Set explicit drag limits (for modal dialogs not added to desktop)
    /// This is used when a dialog runs its own event loop without being added to desktop
    pub fn set_drag_limits(&mut self, limits: Rect) {
        self.explicit_drag_limits = Some(limits);
    }

    /// The columns and rows kept free for the shadow at the far edges
    /// (see [`set_shadow_in_limits`](crate::core::state::set_shadow_in_limits)).
    fn shadow_in_limits(&self) -> (i16, i16) {
        if self.core.state.contains(State::SHADOW) && crate::core::state::shadow_in_limits() {
            shadow_size()
        } else {
            (0, 0)
        }
    }

    /// Constrain window bounds to drag limits
    /// Ensures window is positioned within parent bounds (including shadow)
    /// Matches Borland: `TView` position is constrained during `locate()`
    pub fn constrain_to_limits(&mut self) {
        let limits = self.get_drag_limits();
        let width = self.core.bounds.width();
        let height = self.core.bounds.height();

        // Account for shadow when constraining edges
        let (shadow_x, shadow_y) = self.shadow_in_limits();

        let mut new_x = self.core.bounds.a.x;
        let mut new_y = self.core.bounds.a.y;

        // Apply all drag mode constraints. Far edges first, near edges last,
        // as in Borland TView::moveGrow: when the window cannot fit, the
        // top-left corner stays at the limit instead of going negative.
        // dmLimitHiX: keep right edge (including shadow) within bounds
        new_x = new_x.min(limits.b.x - width - shadow_x);

        // dmLimitHiY: keep bottom edge (including shadow) within bounds
        new_y = new_y.min(limits.b.y - height - shadow_y);

        // dmLimitLoX: keep left edge within bounds
        new_x = new_x.max(limits.a.x);

        // dmLimitLoY: keep top edge within bounds
        new_y = new_y.max(limits.a.y);

        // A move leaves the frame and interior alone: they are window-relative.
        if new_x != self.core.bounds.a.x || new_y != self.core.bounds.a.y {
            self.core.bounds = Rect::new(new_x, new_y, new_x + width, new_y + height);
        }
    }

    /// Give the frame and the interior the window's current size.
    fn layout_frame_and_interior(&mut self) {
        let extent = Rect::new(0, 0, self.core.bounds.width(), self.core.bounds.height());
        self.frame.set_bounds(extent);
        let mut interior_bounds = extent;
        interior_bounds.grow(-1, -1);
        self.interior.set_bounds(interior_bounds);
    }

    /// Move and stretch the frame children by a size change, edge by edge,
    /// through their grow bits (Borland: `TView::calcBounds`).
    fn grow_frame_children(&mut self, dw: i16, dh: i16) {
        for child in &mut self.frame_children {
            let grow = child.grow_mode();
            if grow.is_empty() {
                continue;
            }
            let b = child.bounds();
            child.set_bounds(Rect::new(
                b.a.x + if grow.contains(Grow::LO_X) { dw } else { 0 },
                b.a.y + if grow.contains(Grow::LO_Y) { dh } else { 0 },
                b.b.x + if grow.contains(Grow::HI_X) { dw } else { 0 },
                b.b.y + if grow.contains(Grow::HI_Y) { dh } else { 0 },
            ));
        }
    }

    /// Set the maximum size for zoom operations
    /// Typically set to desktop size when added to desktop
    pub fn set_max_size(&mut self, _max_size: Point) {
        // Store max size as zoom_rect if we want to zoom to it
        // For now, we'll calculate it dynamically in zoom()
    }

    /// Set focus to a specific child by index
    /// Matches Borland: owner->setCurrent(this, normalSelect)
    pub fn set_focus_to_child(&mut self, index: usize) {
        // Moves the focus and broadcasts the change, so the old child's
        // label goes dark (Borland: TGroup::setCurrent).
        self.interior.set_focus_to(index);
    }

    /// Get the union rect of current and previous bounds (for redrawing)
    /// Matches Borland: `TView::locate()` calculates union rect
    /// Returns None if window hasn't moved yet
    pub fn get_redraw_union(&self) -> Option<Rect> {
        self.prev_bounds.map(|prev| {
            // Union of old and new bounds, including shadows
            let mut union = prev.union(&self.core.bounds);

            // Expand by shadow_size on right and bottom for shadow
            // Matches Borland: TView::shadowSize
            let ss = shadow_size();
            union.b.x += ss.0;
            union.b.y += ss.1;

            union
        })
    }

    /// Clear the movement tracking (call after redraw)
    pub fn clear_move_tracking(&mut self) {
        self.prev_bounds = None;
    }

    /// End the modal event loop
    /// Delegates to the interior Group's `end_modal()` method
    /// Set the window number shown in the frame and used by Alt+1..9
    /// selection (Borland: `TWindow::number`).
    pub fn set_number(&mut self, number: u8) {
        self.number = Some(number);
        self.frame.set_number(Some(number));
    }

    /// Get the window number, if assigned.
    pub fn number(&self) -> Option<u8> {
        self.number
    }

    /// Initialize the interior's owner pointer after Window is in its final memory location.
    /// Must be called after any operation that moves the Window (adding to parent, etc.)
    /// This ensures the interior Group has a valid pointer to this Window.
    pub fn init_interior_owner(&mut self) {
        // NOTE: We don't set interior's owner pointer to avoid unsafe casting
        // Color palette resolution is handled without needing parent pointers
    }
}

/// The behaviour of Borland's `TWindow`, expressed as default methods over a
/// `Window` core. A window-shaped type (`Dialog`, `EditWindow`, a downstream
/// custom window) implements the two accessors here plus `GroupLike`, and
/// gets its `View` implementation from [`impl_view_for_window!`](crate::impl_view_for_window), which
/// forwards every `View` method to the `window_*` body below unless the type
/// supplies its own override inline.
///
/// The `window_*` names are the inherited implementations, callable as base
/// calls from an override: `TDialog::handleEvent` starts with
/// `TWindow::handleEvent(event)`, and a `Dialog` override starts with
/// `self.window_handle_event(event)`. Inside these bodies, `self.get_palette()`,
/// `self.valid(..)` and the other `View` hooks dispatch to the outer type, so
/// an override is seen by the base drawing and event code.
pub trait WindowLike: GroupLike {
    fn window(&self) -> &Window;
    fn window_mut(&mut self) -> &mut Window;

    fn window_set_bounds(&mut self, bounds: Rect) {
        let dw = bounds.width() - self.bounds().width();
        let dh = bounds.height() - self.bounds().height();
        self.core_mut().bounds = bounds;
        self.window_mut().layout_frame_and_interior();
        // Frame children (a scroll bar on the border) follow the edges their
        // grow bits anchor them to, by the same rule the interior's children
        // use. One with no grow bits stays where it was put, as Borland leaves
        // any view that declares no growth. A subclass that positions its own
        // frame children, as EditWindow does, is unaffected: its scroll bars
        // carry no grow bits and it recomputes them before it draws.
        if dw != 0 || dh != 0 {
            self.window_mut().grow_frame_children(dw, dh);
        }
    }

    fn window_draw(&mut self, terminal: &mut Terminal) {
        // Build Window's palette chain node for safe palette traversal.
        // Window is a palette-bearing node (CP_BLUE_WINDOW, CP_GRAY_DIALOG, etc.)
        let my_chain_node = crate::core::palette_chain::PaletteChainNode::new(
            self.get_palette(),
            self.get_palette_chain().cloned(),
        );

        // Frame, interior and frame children are window-relative: push each
        // one's origin around its draw (the frame's is (0, 0)).
        self.window_mut()
            .frame
            .set_palette_chain(Some(my_chain_node.clone()));
        self.window_mut().frame.draw(terminal);

        let interior_origin = self.window().interior.bounds().a;
        self.window_mut()
            .interior
            .set_palette_chain(Some(my_chain_node.clone()));
        terminal.push_origin(interior_origin);
        self.window_mut().interior.draw(terminal);
        terminal.pop_origin();

        // Draw frame children (scrollbars, etc.) after interior so they appear on top
        let window = self.window_mut();
        for (child, &hidden) in window.frame_children.iter_mut().zip(&window.frame_hidden) {
            if hidden {
                continue;
            }
            child.set_palette_chain(Some(my_chain_node.clone()));
            terminal.push_origin(child.bounds().a);
            child.draw(terminal);
            terminal.pop_origin();
        }

        // Draw shadow if enabled
        if self.has_shadow() {
            self.draw_shadow(terminal);
        }
    }

    fn window_update_cursor(&self, terminal: &mut Terminal) {
        // Propagate cursor update to interior group, in its space
        terminal.push_origin(self.window().interior.bounds().a);
        self.window().interior.update_cursor(terminal);
        terminal.pop_origin();
    }

    fn window_handle_event(&mut self, event: &mut Event) {
        // Keyboard move/resize mode (Borland: cmResize enters dragView with
        // dmDragMove|dmDragGrow; arrows move, Shift+arrows resize, Enter
        // confirms, Esc restores the saved bounds)
        if event.what == EventType::Command
            && event.command == crate::core::command::CM_RESIZE
            && self.state().contains(crate::core::state::State::ACTIVE)
        {
            self.window_mut().keyboard_resize_saved = Some(self.bounds());
            event.clear();
            return;
        }
        if let Some(saved) = self.window_mut().keyboard_resize_saved {
            if event.what == EventType::Keyboard {
                use crate::core::event::{
                    KB_DOWN, KB_ENTER, KB_ESC, KB_ESC_ESC, KB_LEFT, KB_RIGHT, KB_UP,
                };
                let shift = event
                    .key_modifiers
                    .contains(crate::core::keys::KeyModifiers::SHIFT);
                let (mut dx, mut dy) = (0i16, 0i16);
                match event.key_code {
                    KB_LEFT => dx = -1,
                    KB_RIGHT => dx = 1,
                    KB_UP => dy = -1,
                    KB_DOWN => dy = 1,
                    KB_ENTER => {
                        self.window_mut().keyboard_resize_saved = None;
                        event.clear();
                        return;
                    }
                    KB_ESC | KB_ESC_ESC => {
                        self.set_bounds(saved);
                        self.window_mut().keyboard_resize_saved = None;
                        event.clear();
                        return;
                    }
                    _ => return, // swallow nothing else; stay in mode
                }
                let mut b = self.bounds();
                if shift {
                    // Resize the bottom-right corner, respecting min size
                    b.b.x = (b.b.x + dx).max(b.a.x + self.window_mut().min_size.x);
                    b.b.y = (b.b.y + dy).max(b.a.y + self.window_mut().min_size.y);
                } else {
                    b.a.x += dx;
                    b.a.y += dy;
                    b.b.x += dx;
                    b.b.y += dy;
                }
                self.set_bounds(b);
                event.clear();
                return;
            }
        }

        // Frame children (scroll bars on the frame) are window children in
        // Borland and get the clicks on them, in their own space. They come
        // before the frame so a click on a frame scroll bar does not start a
        // window drag or resize. Mouse positions here are window-local.
        if self.window_mut().frame_children_take_event(event) {
            return;
        }
        if event.what == EventType::Broadcast {
            let window = self.window_mut();
            for (child, &hidden) in window.frame_children.iter_mut().zip(&window.frame_hidden) {
                if !hidden {
                    child.handle_event(event);
                }
            }
        }

        // First, let the frame handle the event (for close button clicks, drag start, etc.)
        self.window_mut().frame.handle_event(event);

        // Check if frame started dragging or resizing
        let frame_dragging = self.window_mut().frame.state().contains(State::DRAGGING);
        let frame_resizing = self.window_mut().frame.state().contains(State::RESIZING);

        if frame_dragging && self.window_mut().drag_offset.is_none() {
            // Frame just started dragging - record offset
            if event.what == EventType::MouseDown || event.what == EventType::MouseMove {
                // Mouse positions are window-local, so the pointer's offset
                // from the top-left corner is the position itself.
                self.window_mut().drag_offset = Some(event.mouse.pos);
                self.set_state_flag(State::DRAGGING, true);
                event.clear(); // Mark event as handled
                return;
            }
        }

        if frame_resizing && self.window_mut().resize_start_size.is_none() {
            // Frame just started resizing - record initial size
            if event.what == EventType::MouseDown || event.what == EventType::MouseMove {
                let mouse_pos = event.mouse.pos;
                // Offset from the bottom-right corner
                // Borland: p = size - event.mouse.where (tview.cc:235)
                self.window_mut().resize_start_size = Some(Point::new(
                    self.bounds().width() - mouse_pos.x,
                    self.bounds().height() - mouse_pos.y,
                ));
                self.set_state_flag(State::RESIZING, true);
                event.clear(); // Mark event as handled
                return;
            }
        }

        // Handle mouse move during drag
        if frame_dragging && self.window_mut().drag_offset.is_some() {
            if event.what == EventType::MouseMove {
                // The pointer in the owner's space is local + our origin; the
                // new origin keeps the pointer at the same offset in the window.
                let (owner_x, owner_y) = self.make_global(event.mouse.pos.x, event.mouse.pos.y);
                let offset = self.window_mut().drag_offset.unwrap();
                let mut new_x = owner_x - offset.x;
                let mut new_y = owner_y - offset.y;

                // Get drag limits from owner (parent bounds)
                // Matches Borland: TView::moveGrow() constrains position to limits
                let limits = self.window_mut().get_drag_limits();
                let width = self.bounds().width();
                let height = self.bounds().height();

                // Account for shadow when constraining edges
                let (shadow_x, shadow_y) = self.window().shadow_in_limits();

                // Apply drag constraints to keep window fully within parent bounds
                // Matches Borland: dmLimitLoX | dmLimitLoY | dmLimitHiX | dmLimitHiY (full containment),
                // far edges first and near edges last (TView::moveGrow).

                // dmLimitHiX: keep right edge (including shadow) within bounds
                new_x = new_x.min(limits.b.x - width - shadow_x);

                // dmLimitHiY: keep bottom edge (including shadow) within bounds
                new_y = new_y.min(limits.b.y - height - shadow_y);

                // dmLimitLoX: keep left edge within bounds (prevent negative x)
                new_x = new_x.max(limits.a.x);

                // dmLimitLoY: keep top edge within bounds (prevent negative y)
                new_y = new_y.max(limits.a.y);

                // Save previous bounds for union rect calculation (Borland's locate pattern)
                self.window_mut().prev_bounds = Some(self.bounds());

                // A move does not touch the window-relative frame and interior
                self.core_mut().bounds = Rect::new(new_x, new_y, new_x + width, new_y + height);

                event.clear(); // Mark event as handled
                return;
            }
        }

        // Handle mouse move during resize
        if frame_resizing && self.window_mut().resize_start_size.is_some() {
            if event.what == EventType::MouseMove {
                let mouse_pos = event.mouse.pos;
                let offset = self.window_mut().resize_start_size.unwrap();

                // New size (Borland: event.mouse.where += p, then use as size);
                // the position is window-local so it is already a size.
                let new_width = (mouse_pos.x + offset.x).max(0) as u16;
                let new_height = (mouse_pos.y + offset.y).max(0) as u16;

                // Apply size constraints (Borland: sizeLimits)
                let (min, max) = self.window_mut().size_limits();
                let mut final_width = new_width.max(min.x as u16).min(max.x as u16);
                let mut final_height = new_height.max(min.y as u16).min(max.y as u16);

                // Constrain size to not exceed parent bounds
                // Borland: TView::moveGrow() constrains both position and size to limits
                let limits = self.window_mut().get_drag_limits();
                let max_width = (limits.b.x - self.bounds().a.x).max(0) as u16;
                let max_height = (limits.b.y - self.bounds().a.y).max(0) as u16;
                final_width = final_width.min(max_width);
                final_height = final_height.min(max_height);

                // Save previous bounds for union rect calculation
                self.window_mut().prev_bounds = Some(self.bounds());

                // Update bounds (maintaining position, changing size)
                let a = self.bounds().a;
                self.window_set_bounds(Rect::new(
                    a.x,
                    a.y,
                    a.x + final_width as i16,
                    a.y + final_height as i16,
                ));

                event.clear(); // Mark event as handled
                return;
            }
        }

        // Check if frame ended dragging
        if !frame_dragging && self.window_mut().drag_offset.is_some() {
            self.window_mut().drag_offset = None;
            self.set_state_flag(State::DRAGGING, false);
        }

        // Check if frame ended resizing
        if !frame_resizing && self.window_mut().resize_start_size.is_some() {
            self.window_mut().resize_start_size = None;
            self.set_state_flag(State::RESIZING, false);
        }

        // Handle ESC key for modal windows
        // Modal windows should close when ESC or ESC ESC is pressed
        if event.what == EventType::Keyboard {
            let is_esc = event.key_code == crate::core::event::KB_ESC;
            let is_esc_esc = event.key_code == crate::core::event::KB_ESC_ESC;

            if (is_esc || is_esc_esc) && self.state().contains(State::MODAL) {
                // Modal window: ESC ends the modal loop with CM_CANCEL
                self.end_modal(CM_CANCEL);
                event.clear();
                return;
            }
        }

        // Handle CM_CLOSE command (Borland: twindow.cc TWindow::handleEvent ~118-132)
        // Frame generates CM_CLOSE on close-button MouseUp. Only a window
        // that can close answers it (Borland: `flags & wfClose`); otherwise
        // it goes on, uncleared, like any command nobody handles.
        if event.what == EventType::Command
            && event.command == CM_CLOSE
            && self.window().frame.is_closeable()
        {
            if self.state().contains(State::MODAL) {
                // Modal: end_modal with CM_CANCEL (Borland converts cmClose → cmCancel)
                self.end_modal(CM_CANCEL);
                event.clear();
            } else if self.window_mut().auto_close {
                // Non-modal default: self-close. Mirrors Borland's
                // TWindow::close(): `if (valid(cmClose)) destroy(this)` — the
                // valid() hook gives children (editors, dialogs) a chance to
                // veto the close ("save changes?"). The event is cleared
                // either way (Borland clears it before calling close()); only
                // State::CLOSED is gated on validation.
                if self.valid(CM_CLOSE) {
                    self.set_state_flag(State::CLOSED, true);
                }
                event.clear();
            } else {
                // Owner opted out of auto-close (set_auto_close(false)) — used
                // by editors that need to prompt "save changes?" before
                // destruction. Leave event uncleared so it bubbles up; owner
                // handles validation and eventual State::CLOSED.
            }
            return; // Don't pass CM_CLOSE to interior
        }

        // Then let the interior handle it (if not already handled), in its
        // own space; the position comes back in ours whatever it became.
        let origin = self.window().interior.bounds().a;
        event.mouse.pos.x -= origin.x;
        event.mouse.pos.y -= origin.y;
        self.window_mut().interior.handle_event(event);
        event.mouse.pos.x += origin.x;
        event.mouse.pos.y += origin.y;
    }

    fn window_set_focus(&mut self, focused: bool) {
        // Mirror Borland: TWindow::setState(sfSelected) forwards sfActive to
        // the window and its frame, so inactive windows draw with the
        // inactive frame palette (see Frame::get_frame_colors).
        self.set_state_flag(State::ACTIVE, focused);
        self.window_mut()
            .frame
            .set_state_flag(State::ACTIVE, focused);

        // The selected window's commands are the enabled ones (Borland:
        // TWindow::setState(sfSelected) enables or disables windowCommands).
        // Owners deselect the old window before selecting the new one.
        if focused {
            self.window().enable_window_commands();
        } else {
            Window::disable_window_commands();
        }

        // Pass the focus to the interior's current view and back, telling
        // the interior's children, so a label linked to that view lights and
        // goes dark with the window. The current view is kept while the
        // window is inactive, so reactivating it focuses the same field.
        // Matches Borland: TGroup::setState(sfFocused) -> current->setState.
        if focused {
            self.window_mut().interior.restore_focus();
        } else {
            self.window_mut().interior.release_focus();
        }
    }

    /// Zoom (maximize) or restore window
    /// Matches Borland: `TWindow::zoom()` toggles between current size and maximum size
    /// In Borland, this is called by owner in response to cmZoom command
    fn window_zoom(&mut self, max_bounds: Rect) {
        let (_min, _max_size) = self.window_mut().size_limits();
        let current_size = Point::new(self.bounds().width(), self.bounds().height());

        // If not at max size, zoom to max, else restore the saved bounds
        let new_bounds =
            if current_size.x != max_bounds.width() || current_size.y != max_bounds.height() {
                // Save current bounds for restore
                self.window_mut().zoom_rect = self.bounds();

                // Zoom to max size (typically desktop bounds)
                max_bounds
            } else {
                self.window_mut().zoom_rect
            };

        // Save previous bounds for redraw union
        self.window_mut().prev_bounds = Some(self.bounds());

        // Update frame, interior and frame children. The frame works its own
        // zoom glyph out from its size against the extent below, so nothing
        // has to remember whether this call zoomed or restored.
        self.window_mut().frame.set_max_bounds(max_bounds);
        self.window_set_bounds(new_bounds);
    }

    /// Validate window before closing with given command
    /// Matches Borland: `TWindow` inherits `TGroup::valid()` which validates all children
    /// Delegates to interior group to validate all children
    fn window_valid(&mut self, command: crate::core::command::CommandId) -> bool {
        self.window_mut().interior.valid(command)
    }

    fn window_get_palette(&self) -> Option<crate::core::palette::Palette> {
        use crate::core::palette::{Palette, palettes};
        if let Some(ref custom) = self.window().custom_palette {
            return Some(Palette::from_slice(custom));
        }
        match self.window().palette_type {
            WindowPaletteType::Blue => Some(Palette::from_slice(palettes::CP_BLUE_WINDOW)),
            WindowPaletteType::Cyan => Some(Palette::from_slice(palettes::CP_CYAN_WINDOW)),
            WindowPaletteType::Gray => Some(Palette::from_slice(palettes::CP_GRAY_WINDOW)),
            WindowPaletteType::Dialog => Some(Palette::from_slice(palettes::CP_GRAY_DIALOG)),
        }
    }

    fn window_init_after_add(&mut self) {
        // Initialize interior owner pointer now that Window is in final position
        self.window_mut().init_interior_owner();
    }

    fn window_constrain_to_parent_bounds(&mut self) {
        self.window_mut().constrain_to_limits();
    }

    fn window_set_owner_extent(&mut self, bounds: Rect) {
        self.window_mut().explicit_drag_limits = Some(bounds);
        // The same rect is what a zoom fills, so the frame can derive its
        // triangle from it however the window came to be its current size.
        let extent = Rect::new(0, 0, bounds.width(), bounds.height());
        self.window_mut().frame.set_max_bounds(extent);
    }
}

impl GroupLike for Window {
    fn group(&self) -> &Group {
        &self.interior
    }
    fn group_mut(&mut self) -> &mut Group {
        &mut self.interior
    }
}

impl WindowLike for Window {
    fn window(&self) -> &Window {
        self
    }
    fn window_mut(&mut self) -> &mut Window {
        self
    }
}

/// Generates the `impl View for $t` of a window-shaped type from its
/// [`WindowLike`] implementation.
///
/// Every `View` method is forwarded to the matching `window_*` base body, so
/// a wrapper can no longer forward selectively and fall back to a trait
/// default by accident. Overrides are written inline and replace the forward
/// for that method only; the base implementation stays reachable through its
/// `window_*` name:
///
/// ```ignore
/// impl_view_for_window!(Dialog {
///     fn handle_event(&mut self, event: &mut Event) {
///         self.window_handle_event(event); // TWindow::handleEvent(event)
///         // dialog-specific handling follows
///     }
///     fn get_palette(&self) -> Option<Palette> {
///         Some(Palette::from_slice(palettes::CP_GRAY_DIALOG))
///     }
/// });
/// ```
#[macro_export]
macro_rules! impl_view_for_window {
    ($t:ty) => {
        $crate::impl_view_for_window!($t {});
    };
    ($t:ty { $( fn $name:ident ( $($args:tt)* ) $( -> $ret:ty )? $body:block )* }) => {
        impl $crate::views::view::View for $t {
            $( fn $name ( $($args)* ) $( -> $ret )? $body )*
            $crate::impl_view_for_window!(@fwd core; $($name)*);
            $crate::impl_view_for_window!(@fwd core_mut; $($name)*);
            $crate::impl_view_for_window!(@fwd set_bounds; $($name)*);
            $crate::impl_view_for_window!(@fwd draw; $($name)*);
            $crate::impl_view_for_window!(@fwd handle_event; $($name)*);
            $crate::impl_view_for_window!(@fwd update_cursor; $($name)*);
            $crate::impl_view_for_window!(@fwd can_focus; $($name)*);
            $crate::impl_view_for_window!(@fwd set_focus; $($name)*);
            $crate::impl_view_for_window!(@fwd window_number; $($name)*);
            $crate::impl_view_for_window!(@fwd as_group; $($name)*);
            $crate::impl_view_for_window!(@fwd as_group_mut; $($name)*);
            $crate::impl_view_for_window!(@fwd zoom; $($name)*);
            $crate::impl_view_for_window!(@fwd valid; $($name)*);
            $crate::impl_view_for_window!(@fwd set_owner_extent; $($name)*);
            $crate::impl_view_for_window!(@fwd get_palette; $($name)*);
            $crate::impl_view_for_window!(@fwd init_after_add; $($name)*);
            $crate::impl_view_for_window!(@fwd constrain_to_parent_bounds; $($name)*);
            $crate::impl_view_for_window!(@fwd as_any; $($name)*);
            $crate::impl_view_for_window!(@fwd as_any_mut; $($name)*);
        }
    };

    // ---- skip a forward when the type overrides the method ----
    (@fwd core; core $($rest:ident)*) => {};
    (@fwd core_mut; core_mut $($rest:ident)*) => {};
    (@fwd set_bounds; set_bounds $($rest:ident)*) => {};
    (@fwd draw; draw $($rest:ident)*) => {};
    (@fwd handle_event; handle_event $($rest:ident)*) => {};
    (@fwd update_cursor; update_cursor $($rest:ident)*) => {};
    (@fwd can_focus; can_focus $($rest:ident)*) => {};
    (@fwd set_focus; set_focus $($rest:ident)*) => {};
    (@fwd window_number; window_number $($rest:ident)*) => {};
    (@fwd as_group; as_group $($rest:ident)*) => {};
    (@fwd as_group_mut; as_group_mut $($rest:ident)*) => {};
    (@fwd zoom; zoom $($rest:ident)*) => {};
    (@fwd valid; valid $($rest:ident)*) => {};
    (@fwd set_owner_extent; set_owner_extent $($rest:ident)*) => {};
    (@fwd get_palette; get_palette $($rest:ident)*) => {};
    (@fwd init_after_add; init_after_add $($rest:ident)*) => {};
    (@fwd constrain_to_parent_bounds; constrain_to_parent_bounds $($rest:ident)*) => {};
    (@fwd as_any; as_any $($rest:ident)*) => {};
    (@fwd as_any_mut; as_any_mut $($rest:ident)*) => {};
    // not this one: keep looking
    (@fwd $m:ident; $other:ident $($rest:ident)*) => {
        $crate::impl_view_for_window!(@fwd $m; $($rest)*);
    };

    // ---- the forwards themselves ----
    (@fwd core;) => {
        fn core(&self) -> &$crate::views::view::ViewCore {
            $crate::views::window::WindowLike::window(self).view_core()
        }
    };
    (@fwd core_mut;) => {
        fn core_mut(&mut self) -> &mut $crate::views::view::ViewCore {
            $crate::views::window::WindowLike::window_mut(self).view_core_mut()
        }
    };
    (@fwd set_bounds;) => {
        fn set_bounds(&mut self, bounds: $crate::core::geometry::Rect) {
            $crate::views::window::WindowLike::window_set_bounds(self, bounds)
        }
    };
    (@fwd draw;) => {
        fn draw(&mut self, terminal: &mut $crate::terminal::Terminal) {
            $crate::views::window::WindowLike::window_draw(self, terminal)
        }
    };
    (@fwd handle_event;) => {
        fn handle_event(&mut self, event: &mut $crate::core::event::Event) {
            $crate::views::window::WindowLike::window_handle_event(self, event)
        }
    };
    (@fwd update_cursor;) => {
        fn update_cursor(&self, terminal: &mut $crate::terminal::Terminal) {
            $crate::views::window::WindowLike::window_update_cursor(self, terminal)
        }
    };
    (@fwd can_focus;) => {
        fn can_focus(&self) -> bool {
            true
        }
    };
    (@fwd set_focus;) => {
        fn set_focus(&mut self, focused: bool) {
            $crate::views::window::WindowLike::window_set_focus(self, focused)
        }
    };
    (@fwd window_number;) => {
        fn window_number(&self) -> Option<u8> {
            $crate::views::window::WindowLike::window(self).number()
        }
    };
    (@fwd as_group;) => {
        fn as_group(&self) -> Option<&dyn $crate::views::group::GroupLike> {
            Some(self)
        }
    };
    (@fwd as_group_mut;) => {
        fn as_group_mut(&mut self) -> Option<&mut dyn $crate::views::group::GroupLike> {
            Some(self)
        }
    };
    (@fwd zoom;) => {
        fn zoom(&mut self, max_bounds: $crate::core::geometry::Rect) {
            $crate::views::window::WindowLike::window_zoom(self, max_bounds)
        }
    };
    (@fwd valid;) => {
        fn valid(&mut self, command: $crate::core::command::CommandId) -> bool {
            $crate::views::window::WindowLike::window_valid(self, command)
        }
    };
    (@fwd set_owner_extent;) => {
        fn set_owner_extent(&mut self, bounds: $crate::core::geometry::Rect) {
            $crate::views::window::WindowLike::window_set_owner_extent(self, bounds)
        }
    };
    (@fwd get_palette;) => {
        fn get_palette(&self) -> Option<$crate::core::palette::Palette> {
            $crate::views::window::WindowLike::window_get_palette(self)
        }
    };
    (@fwd init_after_add;) => {
        fn init_after_add(&mut self) {
            $crate::views::window::WindowLike::window_init_after_add(self)
        }
    };
    (@fwd constrain_to_parent_bounds;) => {
        fn constrain_to_parent_bounds(&mut self) {
            $crate::views::window::WindowLike::window_constrain_to_parent_bounds(self)
        }
    };
    (@fwd as_any;) => {
        fn as_any(&self) -> &dyn ::std::any::Any {
            self
        }
    };
    (@fwd as_any_mut;) => {
        fn as_any_mut(&mut self) -> &mut dyn ::std::any::Any {
            self
        }
    };
}

impl_view_for_window!(Window);

/// Builder for creating windows with a fluent API.
///
/// # Examples
///
/// ```
/// use turbo_vision::views::window::WindowBuilder;
/// use turbo_vision::views::GroupLike;
/// use turbo_vision::views::button::ButtonBuilder;
/// use turbo_vision::core::geometry::Rect;
/// use turbo_vision::core::command::CM_OK;
///
/// // Create a resizable window (default)
/// let mut window = WindowBuilder::new()
///     .bounds(Rect::new(10, 5, 60, 20))
///     .title("My Window")
///     .build();
///
/// // Create a non-resizable window
/// let mut dialog = WindowBuilder::new()
///     .bounds(Rect::new(10, 5, 40, 15))
///     .title("Fixed Size")
///     .resizable(false)
///     .build();
///
/// // Add a button to the window
/// let ok_button = ButtonBuilder::new()
///     .bounds(Rect::new(10, 10, 20, 12))
///     .title("OK")
///     .command(CM_OK)
///     .build();
/// window.add(ok_button);
/// ```
pub struct WindowBuilder {
    bounds: Option<Rect>,
    title: Option<String>,
    resizable: bool,
    closeable: bool,
    palette_type: WindowPaletteType,
    grow_mode: crate::core::state::GrowFlags,
}

impl WindowBuilder {
    /// Creates a new `WindowBuilder` with default values.
    pub fn new() -> Self {
        Self {
            bounds: None,
            title: None,
            resizable: true, // Default to resizable (matches Borland TWindow with wfGrow)
            closeable: true,
            palette_type: WindowPaletteType::Blue,
            // Deliberately not gfGrowAll — see the comment in Window::new_with_palette.
            grow_mode: crate::core::state::Grow::HI_X | crate::core::state::Grow::HI_Y,
        }
    }

    /// Sets the window bounds (required).
    #[must_use]
    pub fn bounds(mut self, bounds: Rect) -> Self {
        self.bounds = Some(bounds);
        self
    }

    /// Sets the window title (required).
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets whether the window is resizable (default: true).
    /// Resizable windows show single-line bottom corners and a resize handle.
    /// Non-resizable windows show double-line bottom corners (like `TDialog`).
    #[must_use]
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Sets whether the window can be closed (default: true; Borland's
    /// `wfClose`): the close icon, `CM_CLOSE` enabled while it is selected,
    /// and an answer to `CM_CLOSE`. See [`Window::set_closeable`].
    #[must_use]
    pub fn closeable(mut self, closeable: bool) -> Self {
        self.closeable = closeable;
        self
    }

    /// Sets the window palette type (default: Blue).
    #[must_use]
    pub fn palette_type(mut self, palette_type: WindowPaletteType) -> Self {
        self.palette_type = palette_type;
        self
    }

    /// Sets the window's grow mode flags (default:
    /// `Grow::HI_X | Grow::HI_Y`, so the window stretches to fill new
    /// desktop space rather than translating like Borland's literal
    /// `gfGrowAll`). Controls how the window's bounds move when its owner
    /// (the Desktop) is resized; see the comment in `Window::new_with_palette` and
    /// `View::grow_mode`.
    #[must_use]
    pub fn grow_mode(mut self, grow_mode: crate::core::state::GrowFlags) -> Self {
        self.grow_mode = grow_mode;
        self
    }

    /// Builds the Window.
    ///
    /// # Panics
    ///
    /// Panics if required fields (bounds, title) are not set.
    pub fn build(self) -> Window {
        let bounds = self.bounds.expect("Window bounds must be set");
        let title = self.title.expect("Window title must be set");

        let frame_palette = match self.palette_type {
            WindowPaletteType::Blue => super::frame::FramePaletteType::EditorWindow,
            WindowPaletteType::Cyan => super::frame::FramePaletteType::HelpWindow,
            WindowPaletteType::Gray | WindowPaletteType::Dialog => {
                super::frame::FramePaletteType::Dialog
            }
        };

        let resizable = match self.palette_type {
            WindowPaletteType::Dialog => false,
            _ => self.resizable,
        };

        let mut window =
            Window::new_with_palette(bounds, &title, frame_palette, self.palette_type, resizable);
        window.set_grow_mode(self.grow_mode);
        window.set_closeable(self.closeable);
        window
    }
}

impl Default for WindowBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_as_large_as_its_limits_keeps_its_top_left_corner() {
        // Borland TView::moveGrow clamps the far edge first and the near edge
        // last, so a window that cannot fit (its shadow hangs past the limit)
        // stays at the limit's origin instead of being pushed to a negative one.
        let mut window = Window::new(Rect::new(0, 0, 100, 28), "Full");
        window.set_drag_limits(Rect::new(0, 0, 100, 28));
        window.constrain_to_limits();
        assert_eq!(window.bounds().a, Point::new(0, 0));
        assert_eq!(window.bounds().b, Point::new(100, 28));
    }

    #[test]
    fn window_like_override_of_get_palette_is_used_by_window_draw() {
        use crate::core::palette::{Palette, palettes};

        struct RedWindow(Window);
        impl GroupLike for RedWindow {
            fn group(&self) -> &Group {
                &self.0.interior
            }
            fn group_mut(&mut self) -> &mut Group {
                &mut self.0.interior
            }
        }
        impl WindowLike for RedWindow {
            fn window(&self) -> &Window {
                &self.0
            }
            fn window_mut(&mut self) -> &mut Window {
                &mut self.0
            }
        }
        crate::impl_view_for_window!(RedWindow {
            fn get_palette(&self) -> Option<Palette> {
                Some(Palette::from_slice(palettes::CP_GRAY_DIALOG))
            }
        });

        let mut terminal = crate::test_util::test_terminal(80, 25);
        let mut plain = Window::new(Rect::new(0, 0, 20, 5), "a");
        let mut red = RedWindow(Window::new(Rect::new(0, 0, 20, 5), "a"));
        plain.set_focus(true);
        red.set_focus(true);

        plain.draw(&mut terminal);
        let plain_cell = terminal.read_cell(0, 0).unwrap();
        red.draw(&mut terminal);
        let red_cell = terminal.read_cell(0, 0).unwrap();

        assert_ne!(
            plain_cell.attr, red_cell.attr,
            "base window_draw must consult the overridden get_palette"
        );
    }

    #[test]
    fn test_new_with_type_gray() {
        let window = Window::new_with_type(
            Rect::new(5, 5, 40, 20),
            "Gray Panel",
            WindowPaletteType::Gray,
        );
        assert_eq!(window.bounds(), Rect::new(5, 5, 40, 20));
    }

    #[test]
    fn test_new_with_type_cyan() {
        let window = Window::new_with_type(
            Rect::new(5, 5, 40, 20),
            "Cyan Window",
            WindowPaletteType::Cyan,
        );
        assert_eq!(window.bounds(), Rect::new(5, 5, 40, 20));
    }

    #[test]
    fn test_new_with_type_blue() {
        let window = Window::new_with_type(
            Rect::new(5, 5, 40, 20),
            "Blue Window",
            WindowPaletteType::Blue,
        );
        assert_eq!(window.bounds(), Rect::new(5, 5, 40, 20));
    }

    #[test]
    fn test_set_focus_propagates_sf_active_to_window_and_frame() {
        let mut window = Window::new(Rect::new(0, 0, 40, 15), "Test");

        window.set_focus(true);
        assert!(window.state().contains(State::ACTIVE));
        assert!(window.frame.state().contains(State::ACTIVE));

        window.set_focus(false);
        assert!(!window.state().contains(State::ACTIVE));
        assert!(!window.frame.state().contains(State::ACTIVE));
    }

    #[test]
    fn test_auto_close_respects_valid() {
        // A child view whose valid() vetoes the close
        struct Vetoer {
            core: ViewCore,
        }
        impl View for Vetoer {
            fn core(&self) -> &ViewCore {
                &self.core
            }

            fn core_mut(&mut self) -> &mut ViewCore {
                &mut self.core
            }

            fn draw(&mut self, _terminal: &mut crate::terminal::Terminal) {}
            fn handle_event(&mut self, _event: &mut Event) {}
            fn valid(&mut self, _command: crate::core::command::CommandId) -> bool {
                false
            }
            fn get_palette(&self) -> Option<crate::core::palette::Palette> {
                None
            }

            fn as_any(&self) -> &dyn std::any::Any {
                self
            }

            fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
                self
            }
        }

        // Window with a vetoing child: CM_CLOSE must NOT mark it closed
        let mut window = Window::new(Rect::new(0, 0, 40, 15), "Test");
        window.add(Vetoer {
            core: ViewCore::new(Rect::new(0, 0, 5, 1)),
        });
        let mut event = Event::command(CM_CLOSE);
        window.handle_event(&mut event);
        assert!(!window.state().contains(State::CLOSED));
        assert_eq!(event.what, EventType::Nothing); // event still consumed

        // Window whose children all validate: CM_CLOSE closes it
        let mut window = Window::new(Rect::new(0, 0, 40, 15), "Test");
        let mut event = Event::command(CM_CLOSE);
        window.handle_event(&mut event);
        assert!(window.state().contains(State::CLOSED));
        assert_eq!(event.what, EventType::Nothing);
    }

    #[test]
    fn test_builder_with_palette_type() {
        let window = WindowBuilder::new()
            .bounds(Rect::new(5, 5, 40, 20))
            .title("Gray Window")
            .palette_type(WindowPaletteType::Gray)
            .build();
        assert_eq!(window.bounds(), Rect::new(5, 5, 40, 20));
    }

    /// A frame child (a scroll bar on the window's border) follows the edge it
    /// is anchored to when the window is resized, by the same grow bits the
    /// interior's children use. Second half of #108.
    #[test]
    fn a_frame_child_follows_the_edge_its_grow_bits_anchor_it_to() {
        use crate::core::state::Grow;
        use crate::views::scrollbar::ScrollBar;

        let mut window = Window::new(Rect::new(0, 0, 40, 10), "Test");

        // A vertical scroll bar hugging the right border, window-relative, with
        // Borland's growth for one: both x edges move, the bottom edge grows.
        let mut bar = ScrollBar::new_vertical(Rect::new(39, 1, 40, 9));
        bar.set_grow_mode(Grow::LO_X | Grow::HI_X | Grow::HI_Y);
        let idx = window.add_frame_child(Box::new(bar));

        window.set_bounds(Rect::new(0, 0, 30, 14));

        let moved = window.get_frame_child_mut(idx).unwrap().bounds();
        assert_eq!(moved.a.x, 29, "the bar's left edge follows the new width");
        assert_eq!(moved.b.x, 30, "and so does its right edge");
        assert_eq!(moved.a.y, 1, "the top edge is anchored, so it stays");
        assert_eq!(moved.b.y, 13, "the bottom edge grows with the window");
    }

    /// The same when the corner is dragged with the mouse, and when the window
    /// is zoomed and restored.
    #[test]
    fn a_frame_child_follows_a_mouse_resize_and_a_zoom() {
        use crate::core::state::Grow;
        use crate::views::scrollbar::ScrollBar;

        let mut window = Window::new(Rect::new(2, 1, 42, 11), "Test");
        let mut bar = ScrollBar::new_vertical(Rect::new(39, 1, 40, 9));
        bar.set_grow_mode(Grow::LO_X | Grow::HI_X | Grow::HI_Y);
        let idx = window.add_frame_child(Box::new(bar));
        let bar = |window: &mut Window| window.get_frame_child_mut(idx).unwrap().bounds();

        window.handle_event(&mut mouse(EventType::MouseDown, 39, 9));
        for (x, y) in [(29, 7), (24, 6), (34, 13)] {
            window.handle_event(&mut mouse(EventType::MouseMove, x, y));
            assert_eq!(window.bounds(), Rect::new(2, 1, x + 3, y + 2));
            assert_eq!(bar(&mut window), Rect::new(x, 1, x + 1, y));
        }
        window.handle_event(&mut mouse(EventType::MouseUp, 34, 13));

        window.zoom(Rect::new(0, 0, 80, 23));
        assert_eq!(bar(&mut window), Rect::new(79, 1, 80, 22), "zoomed");
        window.zoom(Rect::new(0, 0, 80, 23));
        assert_eq!(window.bounds(), Rect::new(2, 1, 37, 15));
        assert_eq!(bar(&mut window), Rect::new(34, 1, 35, 13), "restored");
    }

    /// A frame child with no grow bits keeps its place, which is what Borland
    /// does for any view that declares no growth.
    #[test]
    fn a_frame_child_without_grow_bits_stays_where_it_was_put() {
        use crate::views::scrollbar::ScrollBar;

        let mut window = Window::new(Rect::new(0, 0, 40, 10), "Test");
        let idx =
            window.add_frame_child(Box::new(ScrollBar::new_vertical(Rect::new(39, 1, 40, 9))));

        window.set_bounds(Rect::new(0, 0, 30, 14));

        let same = window.get_frame_child_mut(idx).unwrap().bounds();
        assert_eq!(same, Rect::new(39, 1, 40, 9));
    }

    #[test]
    fn keyboard_resize_mode_moves_resizes_and_restores() {
        use crate::core::command::CM_RESIZE;
        use crate::core::event::{Event, EventType, KB_DOWN, KB_ESC, KB_RIGHT};
        use crate::core::keys::KeyModifiers;

        let mut window = Window::new(Rect::new(10, 5, 40, 15), "Test");
        window.set_focus(true);
        let original = window.bounds();

        // Enter keyboard move/resize mode
        let mut ev = Event::command(CM_RESIZE);
        window.handle_event(&mut ev);
        assert_eq!(ev.what, EventType::Nothing);

        // Arrow moves the whole window
        let mut ev = Event::keyboard(KB_RIGHT);
        window.handle_event(&mut ev);
        assert_eq!(window.bounds().a.x, 11);
        assert_eq!(window.bounds().b.x, 41);

        // Shift+arrow grows the bottom-right corner
        let mut ev = Event::keyboard(KB_DOWN);
        ev.key_modifiers = KeyModifiers::SHIFT;
        window.handle_event(&mut ev);
        assert_eq!(window.bounds().b.y, 16);

        // Esc restores the original bounds and leaves the mode
        let mut ev = Event::keyboard(KB_ESC);
        window.handle_event(&mut ev);
        assert_eq!(window.bounds(), original);

        // Mode is off: arrows no longer move the window
        let mut ev = Event::keyboard(KB_RIGHT);
        window.handle_event(&mut ev);
        assert_eq!(window.bounds(), original);
    }

    // --- Frame children get mouse events and broadcasts ------------------

    fn window_with_frame_bar() -> Window {
        use crate::views::scrollbar::ScrollBar;
        let mut window = Window::new(Rect::new(5, 3, 35, 13), "Bar");
        let mut bar = ScrollBar::new_vertical(Rect::new(29, 1, 30, 9));
        bar.set_params(50, 0, 100, 10, 1);
        bar.set_total(100);
        window.add_frame_child(Box::new(bar));
        window
    }

    fn bar_value(window: &mut Window) -> i32 {
        window
            .get_frame_child_mut(0)
            .and_then(|c| {
                c.as_any()
                    .downcast_ref::<crate::views::scrollbar::ScrollBar>()
            })
            .map(crate::views::scrollbar::ScrollBar::get_value)
            .unwrap()
    }

    fn mouse(what: EventType, x: i16, y: i16) -> Event {
        let mut e = Event::nothing();
        e.what = what;
        e.mouse.buttons = crate::core::event::MB_LEFT_BUTTON;
        e.mouse.pos = Point::new(x, y);
        e
    }

    #[test]
    fn a_click_on_a_frame_scroll_bar_reaches_the_bar() {
        // Matches Borland: a scroll bar on the frame is an ordinary TWindow child.
        let mut window = window_with_frame_bar();
        // Window-local coordinates: the bottom arrow is the bar's last row.
        let mut e = mouse(EventType::MouseDown, 29, 8);
        window.handle_event(&mut e);
        assert_eq!(bar_value(&mut window), 51);
        assert_eq!(e.what, EventType::Nothing, "the click was taken");
        assert_eq!(window.bounds().a, Point::new(5, 3));
        assert!(!window.state().contains(State::DRAGGING));
    }

    #[test]
    fn a_frame_bar_thumb_drag_continues_outside_its_bounds() {
        let mut window = window_with_frame_bar();
        // Thumb sits mid-track; press on it, then move and release far away.
        let mut down = mouse(EventType::MouseDown, 29, 4);
        window.handle_event(&mut down);
        assert_eq!(down.what, EventType::Nothing);
        let before = bar_value(&mut window);
        let mut mv = mouse(EventType::MouseMove, 10, 8);
        window.handle_event(&mut mv);
        assert_ne!(
            bar_value(&mut window),
            before,
            "the drag followed the pointer"
        );
        assert_eq!(
            window.bounds().a,
            Point::new(5, 3),
            "the window did not move"
        );
        let mut up = mouse(EventType::MouseUp, 10, 8);
        window.handle_event(&mut up);
        let after = bar_value(&mut window);
        let mut mv = mouse(EventType::MouseMove, 10, 1);
        window.handle_event(&mut mv);
        assert_eq!(bar_value(&mut window), after, "the drag ended on release");
    }

    #[test]
    fn a_frame_bar_gets_the_auto_repeat_broadcast() {
        let mut window = window_with_frame_bar();
        let mut down = mouse(EventType::MouseDown, 29, 8);
        window.handle_event(&mut down);
        window
            .get_frame_child_mut(0)
            .and_then(|c| {
                c.as_any_mut()
                    .downcast_mut::<crate::views::scrollbar::ScrollBar>()
            })
            .unwrap()
            .make_repeat_due_for_test();
        let mut e = Event::broadcast(crate::core::command::CM_MOUSE_AUTO_REPEAT);
        window.handle_event(&mut e);
        assert!(bar_value(&mut window) > 51, "the held arrow repeated");
    }

    #[test]
    fn a_lost_release_does_not_capture_the_next_press() {
        use crate::views::scrollbar::ScrollBar;
        let mut window = window_with_frame_bar();
        let mut second = ScrollBar::new_horizontal(Rect::new(1, 9, 20, 10));
        second.set_params(5, 0, 10, 2, 1);
        window.add_frame_child(Box::new(second));
        // Thumb press on bar 0, release never delivered (pointer left the window).
        let mut down = mouse(EventType::MouseDown, 29, 4);
        window.handle_event(&mut down);
        // Press on the second bar's right arrow must reach it.
        let mut e = mouse(EventType::MouseDown, 19, 9);
        window.handle_event(&mut e);
        assert_eq!(e.what, EventType::Nothing, "the second bar took the press");
        let v = window
            .get_frame_child_mut(1)
            .and_then(|c| c.as_any().downcast_ref::<ScrollBar>())
            .map(ScrollBar::get_value)
            .unwrap();
        assert_eq!(v, 6);
    }

    #[test]
    fn a_move_without_a_button_after_a_lost_release_leaves_the_thumb() {
        let mut window = window_with_frame_bar();
        let mut down = mouse(EventType::MouseDown, 29, 4);
        window.handle_event(&mut down);
        let before = bar_value(&mut window);
        let mut mv = mouse(EventType::MouseMove, 29, 8);
        mv.mouse.buttons = 0;
        window.handle_event(&mut mv);
        assert_eq!(bar_value(&mut window), before);
        // A later move over the bar, still without a button, stays inert.
        let mut mv = mouse(EventType::MouseMove, 29, 7);
        mv.mouse.buttons = 0;
        window.handle_event(&mut mv);
        assert_eq!(bar_value(&mut window), before);
    }

    // --- Labels follow the focus across window (de)activation -----------

    use crate::views::input_line::InputLine;
    use crate::views::label::Label;

    /// A window with `n` fields, each with a label on its left, on rows 1,
    /// 3, 5, ... of the interior. Returns the label handles.
    fn labelled_window(
        bounds: Rect,
        n: usize,
    ) -> (Window, Vec<crate::views::handle::Handle<Label>>) {
        let mut window = Window::new(bounds, "Fields");
        let mut labels = Vec::new();
        for i in 0..n {
            let y = 1 + 2 * i as i16;
            let field = window.add_typed(InputLine::new(Rect::new(12, y, 30, y + 1), 10));
            let mut label = Label::new(Rect::new(1, y, 10, y + 1), "~F~ield:");
            label.set_link(field.id());
            labels.push(window.add_typed(label));
        }
        (window, labels)
    }

    fn lit(
        app: &mut crate::app::Application,
        id: crate::views::view::ViewId,
        labels: &[crate::views::handle::Handle<Label>],
    ) -> Vec<bool> {
        let window = app
            .desktop
            .child_by_id_mut(id)
            .unwrap()
            .as_any_mut()
            .downcast_mut::<Window>()
            .unwrap();
        labels
            .iter()
            .map(|&h| window.get(h).unwrap().is_lit())
            .collect()
    }

    fn click(app: &mut crate::app::Application, x: i16, y: i16) {
        use crate::core::event::MB_LEFT_BUTTON;
        let p = Point::new(x, y);
        app.step(
            &mut (),
            Some(Event::mouse(EventType::MouseDown, p, MB_LEFT_BUTTON, false)),
        );
        app.step(&mut (), Some(Event::mouse(EventType::MouseUp, p, 0, false)));
    }

    #[test]
    fn only_the_focused_fields_label_is_lit_after_tab_and_clicks() {
        // Matches Borland: TView::setState(sfFocused) tells the owner, and
        // each TLabel lights only while its link holds the focus.
        let mut app =
            crate::app::Application::with_terminal(crate::test_util::test_terminal(60, 24));
        let (window, labels) = labelled_window(Rect::new(2, 2, 50, 12), 3);
        let id = app.desktop.add(window);
        assert_eq!(lit(&mut app, id, &labels), [true, false, false]);
        app.step(&mut (), Some(Event::keyboard(crate::core::event::KB_TAB)));
        assert_eq!(lit(&mut app, id, &labels), [false, true, false]);
        // Field 3: interior row 5, column 15; the interior starts one cell
        // inside the window's corner, and the desktop below the menu row.
        let d = app.desktop.bounds().a;
        click(&mut app, d.x + 2 + 1 + 15, d.y + 2 + 1 + 5);
        assert_eq!(lit(&mut app, id, &labels), [false, false, true]);
        // An empty spot in the same window changes nothing.
        click(&mut app, d.x + 2 + 1 + 40, d.y + 2 + 1 + 7);
        assert_eq!(lit(&mut app, id, &labels), [false, false, true]);
    }

    #[test]
    fn a_reactivated_window_keeps_its_focused_field_and_label() {
        // Matches Borland: TGroup::setState(sfFocused) passes the focus to
        // `current` and back, so an inactive window's labels go dark and
        // its current view is the one focused again on reactivation.
        let mut app =
            crate::app::Application::with_terminal(crate::test_util::test_terminal(80, 24));
        let (window, labels) = labelled_window(Rect::new(2, 2, 50, 12), 3);
        let id = app.desktop.add(window);
        app.step(&mut (), Some(Event::keyboard(crate::core::event::KB_TAB)));
        assert_eq!(lit(&mut app, id, &labels), [false, true, false]);

        // Another window takes over: every label of the first goes dark.
        app.desktop
            .add(Window::new(Rect::new(40, 10, 70, 20), "Other"));
        assert_eq!(lit(&mut app, id, &labels), [false, false, false]);

        // Back to the first window: field 2 again, and only its label.
        app.step(&mut (), Some(Event::command(crate::core::command::CM_NEXT)));
        assert_eq!(lit(&mut app, id, &labels), [false, true, false]);

        // Clicking the other window and then this one does the same.
        let d = app.desktop.bounds().a;
        click(&mut app, d.x + 60, d.y + 15);
        assert_eq!(lit(&mut app, id, &labels), [false, false, false]);
        click(&mut app, d.x + 2 + 1 + 30, d.y + 2 + 1 + 7);
        assert_eq!(lit(&mut app, id, &labels), [false, true, false]);
    }

    #[test]
    fn labels_in_a_nested_page_follow_window_activation() {
        use crate::views::tabbed_pane::TabbedPane;
        let mut app =
            crate::app::Application::with_terminal(crate::test_util::test_terminal(80, 24));
        let mut window = Window::new(Rect::new(2, 2, 50, 14), "Pane");
        let mut pane = TabbedPane::new(Rect::new(0, 0, 46, 10));
        let mut page = Group::new(pane.page_area());
        let mut label_ids = Vec::new();
        for i in 0..2 {
            let y = 1 + 2 * i as i16;
            let field = page.add(InputLine::new(Rect::new(12, y, 30, y + 1), 10));
            let mut label = Label::new(Rect::new(1, y, 10, y + 1), "~F~ield:");
            label.set_link(field);
            label_ids.push(page.add(label));
        }
        pane.add_page("~O~ne", page);
        let pane = window.add_typed(pane);
        let id = app.desktop.add(window);
        let page_lit = |app: &mut crate::app::Application| -> Vec<bool> {
            let window = app
                .desktop
                .child_by_id_mut(id)
                .unwrap()
                .as_any_mut()
                .downcast_mut::<Window>()
                .unwrap();
            let page = window.get_mut(pane).unwrap().page_mut(0).unwrap();
            label_ids
                .iter()
                .map(|&l| {
                    page.child_by_id(l)
                        .unwrap()
                        .as_any()
                        .downcast_ref::<Label>()
                        .unwrap()
                        .is_lit()
                })
                .collect()
        };
        assert_eq!(page_lit(&mut app), [true, false]);
        app.step(&mut (), Some(Event::keyboard(crate::core::event::KB_TAB)));
        assert_eq!(page_lit(&mut app), [false, true]);

        app.desktop
            .add(Window::new(Rect::new(50, 14, 78, 22), "Other"));
        assert_eq!(page_lit(&mut app), [false, false]);
        app.step(&mut (), Some(Event::command(crate::core::command::CM_NEXT)));
        assert_eq!(page_lit(&mut app), [false, true]);
    }

    /// How far a 20x5 window with a shadow ends from the far corner of its
    /// limits: put there, dragged there, and as a modal dialog.
    fn far_corners(limit_shadow: bool) -> [Point; 3] {
        use crate::app::Application;
        use crate::core::event::MB_LEFT_BUTTON;
        use crate::views::dialog::Dialog;

        crate::core::state::set_shadow_in_limits(limit_shadow);
        let mut app = Application::with_terminal(crate::test_util::test_terminal(60, 20));
        let far = Rect::new(40, 15, 60, 20);

        app.desktop.add(Window::new(far, "Added"));
        let added = app.desktop.child_at(0).bounds().b;

        let mut window = Window::new(Rect::new(0, 0, 20, 5), "Dragged");
        window.set_drag_limits(Rect::new(0, 0, 60, 20));
        for (what, x, y) in [(EventType::MouseDown, 8, 0), (EventType::MouseMove, 90, 50)] {
            window.handle_event(&mut Event::mouse(
                what,
                Point::new(x, y),
                MB_LEFT_BUTTON,
                false,
            ));
        }

        let mut dialog = Dialog::new(far, "Modal");
        dialog.prepare_modal(&mut app);
        crate::core::state::set_shadow_in_limits(true);
        // Windows are placed inside the desktop, a modal dialog on the screen.
        let desktop = app.desktop.get_bounds();
        [
            Point::new(desktop.width() - added.x, desktop.height() - added.y),
            Point::new(60 - window.bounds().b.x, 20 - window.bounds().b.y),
            Point::new(
                desktop.b.x - dialog.bounds().b.x,
                desktop.b.y - dialog.bounds().b.y,
            ),
        ]
    }

    #[test]
    fn a_window_reaches_the_edge_when_its_shadow_may_go_past_it() {
        let (x, y) = shadow_size();
        assert_eq!(far_corners(true), [Point::new(x, y); 3]);
        assert_eq!(far_corners(false), [Point::new(0, 0); 3]);
    }
}
