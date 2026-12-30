// (C) 2025 - Enzo Lombardi

//! View trait - base interface for all UI components with event handling and drawing.

use crate::core::draw::DrawBuffer;
use crate::core::event::Event;
use crate::core::geometry::Rect;
use crate::core::palette::Attr;
use crate::core::state::Options;
use crate::core::state::{SHADOW_ATTR, State, StateFlags, shadow_size};
use crate::terminal::Terminal;
use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Unique identifier for a view within a Group
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ViewId(usize);

impl ViewId {
    /// Generate a new unique `ViewId`
    pub(crate) fn new() -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(1);
        ViewId(NEXT_ID.fetch_add(1, Ordering::Relaxed))
    }

    /// Get the `ViewId` as a u16 for embedding in event fields.
    /// `ViewId` values are small sequential numbers that fit in u16.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "ViewIds are small sequential numbers that fit in u16"
    )]
    pub fn as_u16(self) -> u16 {
        self.0 as u16
    }

    /// Reconstruct a `ViewId` from a u16 value.
    pub fn from_u16(val: u16) -> Self {
        ViewId(val as usize)
    }
}

/// The fields Borland declares once in `TView` and every subclass inherits.
/// Each view owns exactly one of these and hands it back from `View::core()`.
#[derive(Clone, Default)]
pub struct ViewCore {
    pub bounds: Rect,
    pub state: StateFlags,
    pub options: Options,
    pub grow_mode: crate::core::state::GrowFlags,
    pub palette_chain: Option<crate::core::palette_chain::PaletteChainNode>,
}

impl std::fmt::Debug for ViewCore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ViewCore")
            .field("bounds", &self.bounds)
            .field("state", &self.state)
            .field("options", &self.options)
            .field("grow_mode", &self.grow_mode)
            .field("palette_chain", &self.palette_chain.is_some())
            .finish()
    }
}

impl ViewCore {
    pub fn new(bounds: Rect) -> Self {
        Self {
            bounds,
            ..Self::default()
        }
    }

    pub fn with_options(bounds: Rect, options: Options) -> Self {
        Self {
            bounds,
            options,
            ..Self::default()
        }
    }
}

/// View trait - all UI components implement this
///
/// ## Owner/Parent Communication Pattern
///
/// Unlike Borland's `TView` which stores an `owner` pointer to the parent `TGroup`,
/// Rust views communicate with parents through event propagation:
///
/// **Borland Pattern:**
/// ```cpp
/// void TButton::press() {
///     message(owner, evBroadcast, command, this);
/// }
/// ```
///
/// **Rust Pattern:**
/// ```ignore
/// fn handle_event(&mut self, event: &mut Event) {
///     // Transform event to send message upward
///     *event = Event::command(self.command);
///     // Event bubbles up through Group::handle_event() call stack
/// }
/// ```
///
/// This achieves the same result (child-to-parent communication) without raw pointers,
/// using Rust's ownership system and the call stack for context.
pub trait View {
    /// Base fields shared by every view (Borland: the `TView` data members).
    fn core(&self) -> &ViewCore;
    fn core_mut(&mut self) -> &mut ViewCore;

    /// The rectangle this view occupies in its owner's coordinate space
    /// (Borland: `origin` and `size`). A child at `(2, 3)` stays at `(2, 3)`
    /// however its owner moves.
    fn bounds(&self) -> Rect {
        self.core().bounds
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.core_mut().bounds = bounds;
    }
    /// The view's own coordinate space, `(0, 0)` to its size (Borland:
    /// `TView::getExtent`). This is the rectangle `draw` writes into and the
    /// space mouse positions arrive in.
    fn extent(&self) -> Rect {
        let b = self.core().bounds;
        Rect::new(0, 0, b.b.x - b.a.x, b.b.y - b.a.y)
    }
    fn draw(&mut self, terminal: &mut Terminal);
    fn handle_event(&mut self, event: &mut Event);
    fn can_focus(&self) -> bool {
        false
    }

    /// Set focus state - default implementation uses `State::FOCUSED` flag
    /// Views should override only if they need custom focus behavior
    fn set_focus(&mut self, focused: bool) {
        self.set_state_flag(State::FOCUSED, focused);
    }

    /// Window number for Alt+1..9 selection (Borland: `TWindow::number`).
    ///
    /// `None` for views that aren't numbered windows (Borland wnNoNumber).
    fn window_number(&self) -> Option<u8> {
        None
    }

    /// Check if view is focused - reads `State::FOCUSED` flag
    fn is_focused(&self) -> bool {
        self.get_state_flag(State::FOCUSED)
    }

    /// Get view option flags (`Options::SELECTABLE`, `Options::PRE_PROCESS`, `Options::POST_PROCESS`, etc.)
    fn options(&self) -> Options {
        self.core().options
    }

    /// Set view option flags
    fn set_options(&mut self, options: Options) {
        self.core_mut().options = options;
    }

    /// Get view state flags
    fn state(&self) -> StateFlags {
        self.core().state
    }

    /// Set view state flags
    fn set_state(&mut self, state: StateFlags) {
        self.core_mut().state = state;
    }

    /// Get this view's grow mode flags (Borland: `TView::growMode`).
    ///
    /// Controls how the view's edges move when its parent Group is resized.
    /// See `Grow::LO_X`, `Grow::LO_Y`, `Grow::HI_X`, `Grow::HI_Y`
    /// and `Grow::ALL` in `core::state`. The default is `0` (fixed size
    /// and position relative to the parent's origin), matching Borland's
    /// default `growMode = 0`.
    fn grow_mode(&self) -> crate::core::state::GrowFlags {
        self.core().grow_mode
    }

    /// Set this view's grow mode flags (Borland: `TView::growMode`).
    ///
    /// The default implementation is a no-op; views that participate in
    /// parent-resize layout store the flags in a field and override both
    /// `grow_mode()` and `set_grow_mode()`.
    fn set_grow_mode(&mut self, grow_mode: crate::core::state::GrowFlags) {
        self.core_mut().grow_mode = grow_mode;
    }

    /// Set or clear specific state flag(s)
    /// Matches Borland's `TView::setState(ushort` aState, Boolean enable)
    /// If enable is true, sets the flag(s), otherwise clears them
    fn set_state_flag(&mut self, flag: StateFlags, enable: bool) {
        let current = self.state();
        if enable {
            self.set_state(current | flag);
        } else {
            self.set_state(current & !flag);
        }
    }

    /// Check if specific state flag(s) are set
    /// Matches Borland's `TView::getState(ushort` aState)
    fn get_state_flag(&self, flag: StateFlags) -> bool {
        (self.state() & flag) == flag
    }

    /// Check if view has shadow enabled
    fn has_shadow(&self) -> bool {
        self.state().contains(State::SHADOW)
    }

    /// Get bounds including shadow area
    fn shadow_bounds(&self) -> Rect {
        let mut bounds = self.bounds();
        if self.has_shadow() {
            let ss = shadow_size();
            bounds.b.x += ss.0;
            bounds.b.y += ss.1;
        }
        bounds
    }

    /// Update cursor state (called after draw)
    /// Views that need to show a cursor when focused should override this
    fn update_cursor(&self, _terminal: &mut Terminal) {
        // Default: do nothing (cursor stays hidden)
    }

    /// Zoom (maximize/restore) the view with given maximum bounds
    /// Matches Borland: `TWindow::zoom()` toggles between current and max size
    /// Default implementation does nothing (only windows support zoom)
    fn zoom(&mut self, _max_bounds: Rect) {
        // Default: do nothing (only Window implements zoom)
    }

    /// Validate the view before performing a command (usually closing)
    /// Matches Borland: `TView::valid(ushort` command) - returns Boolean
    /// Returns true if the view's state is valid for the given command
    /// Used for "Save before closing?" type scenarios and input validation
    ///
    /// # Arguments
    /// * `command` - The command being performed (`CM_OK`, `CM_CANCEL`, `CM_RELEASED_FOCUS`, etc.)
    ///
    /// # Returns
    /// * `true` - View state is valid, command can proceed
    /// * `false` - View state is invalid, command should be blocked
    ///
    /// Default implementation always returns true (no validation)
    fn valid(&mut self, _command: crate::core::command::CommandId) -> bool {
        true
    }

    /// Downcast to concrete type (immutable)
    /// Allows accessing specific view type methods from trait object
    fn as_any(&self) -> &dyn std::any::Any;

    /// Called periodically while the application is idle, so animations and
    /// timers can advance (Borland: `TProgram::idle`, which keeps running
    /// during `execView`). Overlay widgets added with
    /// `Application::add_overlay_widget` get this on every idle tick; the
    /// default does nothing.
    fn idle(&mut self) {}

    /// The container interface of this view, if it is one (Borland:
    /// `dynamic_cast<TGroup*>`). Containers built on `Group` return `Some`;
    /// leaf views keep the default `None`. `Application::exec_view` uses it
    /// to read a modal view's end state without knowing its concrete type.
    fn as_group(&self) -> Option<&dyn crate::views::group::GroupLike> {
        None
    }
    fn as_group_mut(&mut self) -> Option<&mut dyn crate::views::group::GroupLike> {
        None
    }

    /// Downcast to concrete type (mutable)
    /// Allows accessing specific view type methods from trait object
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;

    /// Dump this view's region of the terminal buffer to an ANSI file for debugging
    fn dump_to_file(&self, terminal: &Terminal, path: &str) -> io::Result<()> {
        let bounds = self.shadow_bounds();
        terminal.dump_region(
            bounds.a.x as u16,
            bounds.a.y as u16,
            (bounds.b.x - bounds.a.x) as u16,
            (bounds.b.y - bounds.a.y) as u16,
            path,
        )
    }

    /// Get the union rect of previous and current bounds for redrawing
    /// Matches Borland: `TView::locate()` calculates union of old and new bounds
    /// Returns None if the view hasn't moved since last redraw
    /// Used by Desktop to implement Borland's drawUnderRect pattern
    fn get_redraw_union(&self) -> Option<Rect> {
        None // Default: no movement tracking
    }

    /// Clear movement tracking after redrawing
    /// Matches Borland: Called after drawUnderRect completes
    fn clear_move_tracking(&mut self) {
        // Default: do nothing (no movement tracking)
    }

    /// Convert a point in this view's space to its owner's space
    /// (Borland: `TView::makeGlobal`, but one hop: there is no owner chain to
    /// walk, and a group translates as it dispatches, so one hop is all a
    /// view ever needs).
    fn make_global(&self, local_x: i16, local_y: i16) -> (i16, i16) {
        let bounds = self.bounds();
        (bounds.a.x + local_x, bounds.a.y + local_y)
    }

    /// Convert a point in the owner's space to this view's space (Borland:
    /// `TView::makeLocal`, one hop; see `make_global`).
    fn make_local(&self, owner_x: i16, owner_y: i16) -> (i16, i16) {
        let bounds = self.bounds();
        (owner_x - bounds.a.x, owner_y - bounds.a.y)
    }

    /// Draw shadow for this view
    /// Draws a shadow offset dynamically based on terminal cell aspect ratio
    /// Shadow is semi-transparent - darkens the underlying content by 50%
    /// This matches the Borland Turbo Vision behavior more closely
    fn draw_shadow(&self, terminal: &mut Terminal) {
        // Local coordinates: the shadow hangs off the right and bottom of the extent
        draw_shadow_bounds(terminal, self.extent());
    }

    /// Get the linked control `ViewId` for labels
    /// Matches Borland: `TLabel::link` field
    /// Returns Some(ViewId) if this is a label with a linked control, None otherwise
    /// Used by Group to implement focus transfer when clicking labels
    fn label_link(&self) -> Option<ViewId> {
        None // Default: not a label or no link
    }

    /// Whether the view takes the focus when it answers a key that the
    /// focused view had no use for, as a check box does with the `~` letter
    /// of its label. A button does not: its letter only presses it.
    ///
    /// Matches Borland: `TCluster::handleEvent`, which calls `focus()` before
    /// `press()`. Default: false.
    fn focus_on_hotkey(&self) -> bool {
        false
    }

    /// Whether this view only watches the pointer, as a tooltip does.
    ///
    /// A group shows such a view every mouse event over it, then routes the
    /// event on as if the view were not there, so a view drawn on top of the
    /// controls does not take their clicks. Default: false.
    fn watches_pointer(&self) -> bool {
        false
    }

    /// Initialize internal owner pointers after view is added to parent and won't move
    /// This is called by parent's `add()` method after the view is in its final position
    /// Views that contain other views by value should override this to set up owner chains
    /// Default implementation does nothing
    fn init_after_add(&mut self) {
        // Default: no action needed
    }

    /// Constrain view bounds to parent/owner bounds
    /// Used after positioning (e.g., centering) to ensure view stays within valid area
    /// Matches Borland: `TView::locate()` constrains position to owner bounds
    fn constrain_to_parent_bounds(&mut self) {
        // Default: no action needed (only windows need this)
    }

    /// Set the QCell-based palette chain node for this view.
    /// Called by parent (Group/Window) during draw to establish the safe owner chain.
    fn set_palette_chain(&mut self, node: Option<crate::core::palette_chain::PaletteChainNode>) {
        self.core_mut().palette_chain = node;
    }

    /// Get the QCell-based palette chain node for this view.
    /// Used by `map_color()` to safely walk the owner chain.
    fn get_palette_chain(&self) -> Option<&crate::core::palette_chain::PaletteChainNode> {
        self.core().palette_chain.as_ref()
    }

    /// Tell the view how big its owner is, for drag and resize limits
    /// (Borland: `TFrame::dragWindow` reads `owner->owner->getExtent()`).
    /// Called by `Desktop` when adding windows.
    fn set_owner_extent(&mut self, _extent: crate::core::geometry::Rect) {
        // Default: do nothing (only Window needs this)
    }

    /// Get this view's palette for the Borland indirect palette system
    /// Matches Borland: `TView::getPalette()`
    ///
    /// Returns a Palette that maps this view's logical color indices to the parent's indices.
    /// When resolving colors, the system walks up the owner chain remapping through palettes
    /// until reaching the Application which has actual color attributes.
    ///
    /// # Returns
    /// * `Some(Palette)` - This view has a palette for color remapping
    /// * `None` - This view has no palette (transparent to color mapping)
    fn get_palette(&self) -> Option<crate::core::palette::Palette>;

    /// Map a logical color index to an actual color attribute
    /// Matches Borland: `TView::mapColor(uchar` index)
    ///
    /// Walks up the owner chain, remapping the color index through each view's palette
    /// until reaching a view with no owner (Application), which provides actual attributes.
    ///
    /// # Arguments
    /// * `color_index` - Logical color index (1-based, 0 = error color)
    ///
    /// # Returns
    /// The final color attribute
    fn map_color(&self, color_index: u8) -> crate::core::palette::Attr {
        use crate::core::palette::palettes;

        // Borland's errorAttr = 0xCF (Light Red/Magenta background, White foreground)
        const ERROR_ATTR: u8 = 0xCF;

        if color_index == 0 {
            return Attr::from_u8(ERROR_ATTR);
        }

        let mut color = color_index;

        // Step 1: Remap through this view's own palette
        if let Some(palette) = self.get_palette() {
            if !palette.is_empty() {
                if color as usize > palette.len() {
                    return Attr::from_u8(ERROR_ATTR);
                }
                color = palette.get(color as usize);
                if color == 0 {
                    return Attr::from_u8(ERROR_ATTR);
                }
            }
        }

        // Step 2: Walk up the owner chain via QCell-based palette chain.
        // Matches Borland: TView::mapColor() traverses owner->getPalette() up to
        // TApplication. Views without a palette (get_palette returns None) are
        // transparent. The chain stops when there's no parent.
        if let Some(chain_node) = self.get_palette_chain() {
            color = chain_node.remap_color(color);
            if color == 0 {
                return Attr::from_u8(ERROR_ATTR);
            }
        }
        // Views without a palette chain (top-level views like MenuBar, StatusLine)
        // skip the chain walk and go directly to the app palette.

        // Step 3: Resolve through application palette (1-indexed)
        palettes::get_app_color(color).unwrap_or(Attr::from_u8(ERROR_ATTR))
    }
}

/// Draw a child view in its own coordinate space: push its origin, draw,
/// pop. Every owner that holds children by value uses this.
pub fn draw_child(terminal: &mut Terminal, child: &mut (impl View + ?Sized)) {
    terminal.draw_view(child);
}

/// Hand an event to a child view in the child's coordinate space and put
/// the mouse position back into the owner's space afterwards, whatever the
/// child turned the event into. The unconditional restore is how a control
/// reports a screen anchor upward (History, `ComboBox`) without an owner chain.
pub fn dispatch_to_child(child: &mut (impl View + ?Sized), event: &mut Event) {
    let origin = child.bounds().a;
    event.mouse.pos.x -= origin.x;
    event.mouse.pos.y -= origin.y;
    child.handle_event(event);
    event.mouse.pos.x += origin.x;
    event.mouse.pos.y += origin.y;
}

/// Helper to draw a line to the terminal
pub fn write_line_to_terminal(terminal: &mut Terminal, x: i16, y: i16, buf: &DrawBuffer) {
    terminal.write_line(x, y, &buf.data);
}

thread_local! {
    /// Set with [`set_shadow_attr`].
    static SHADOW_COLORS: std::cell::Cell<Option<Attr>> = const { std::cell::Cell::new(None) };
}

/// Give the text under a shadow this attribute, as Borland's `shadowAttr`
/// does. `None`, the default, darkens each cell's own colors by half.
///
/// Darkening maps the 16 named colors to the nearest of the 16 and keeps true
/// colors true. On a dark theme it hardly shows, which is a reason to choose
/// the attribute. The setting is per thread, like the application palette.
/// Redraw the screen after a change
/// ([`Application::needs_redraw`](crate::app::Application::needs_redraw)).
pub fn set_shadow_attr(attr: Option<Attr>) {
    SHADOW_COLORS.set(attr);
}

/// The attribute set with [`set_shadow_attr`].
pub fn shadow_attr() -> Option<Attr> {
    SHADOW_COLORS.get()
}

/// What a cell with `attr` looks like under a shadow.
fn shaded(attr: Attr) -> Attr {
    const SHADOW_FACTOR: f32 = 0.5; // Darken to 50% of original brightness

    shadow_attr().unwrap_or_else(|| attr.darken(SHADOW_FACTOR))
}

/// Draw shadow for arbitrary bounds (for non-view elements like temporary dropdowns)
///
/// Note: Views should use the `draw_shadow()` trait method instead, which gets bounds
/// from `self.bounds()` following the principle "bounds should not be passed down".
/// This standalone function is only for special cases where you're drawing shadows
/// for elements that aren't views (e.g., temporary dropdowns).
pub fn draw_shadow_bounds(terminal: &mut Terminal, bounds: Rect) {
    let ss = shadow_size();
    let mut buf = DrawBuffer::new(ss.0 as usize);

    // Draw right edge shadow (ss.0 columns wide, offset by ss.1 vertically)
    // Read existing cells and darken them for semi-transparency
    for y in (bounds.a.y + ss.1)..(bounds.b.y + ss.1) {
        for i in 0..ss.0 {
            let x = bounds.b.x + i;

            // Read the existing cell at this position
            if let Some(existing_cell) = terminal.read_cell(x, y) {
                let shaded_attr = shaded(existing_cell.attr);
                buf.put_char(i as usize, existing_cell.ch, shaded_attr);
            } else {
                // Out of bounds - use default shadow
                let default_attr = Attr::from_u8(SHADOW_ATTR);
                buf.put_char(i as usize, ' ', default_attr);
            }
        }
        write_line_to_terminal(terminal, bounds.b.x, y, &buf);
    }

    // Draw bottom edge shadow (offset by ss.0 horizontally, excludes right shadow area to prevent double-darkening)
    // A view narrower than its shadow has no bottom part.
    let bottom_width = (bounds.b.x - bounds.a.x - ss.0).max(0) as usize;
    let mut bottom_buf = DrawBuffer::new(bottom_width);

    let shadow_y = bounds.b.y;
    for i in 0..bottom_width {
        let x = bounds.a.x + ss.0 + i as i16;

        // Read the existing cell at this position
        if let Some(existing_cell) = terminal.read_cell(x, shadow_y) {
            let shaded_attr = shaded(existing_cell.attr);
            bottom_buf.put_char(i, existing_cell.ch, shaded_attr);
        } else {
            // Out of bounds - use default shadow
            let default_attr = Attr::from_u8(SHADOW_ATTR);
            bottom_buf.put_char(i, ' ', default_attr);
        }
    }
    write_line_to_terminal(terminal, bounds.a.x + ss.0, bounds.b.y, &bottom_buf);
}

/// A boxed view is itself a view, so `GroupLike::add` can take boxed and
/// unboxed views alike and older `add(Box::new(v))` calls keep compiling.
macro_rules! forward_view_through_box {
    ($t:ty) => {
        impl<T: View + ?Sized> View for $t {
            fn core(&self) -> &ViewCore {
                (**self).core()
            }
            fn core_mut(&mut self) -> &mut ViewCore {
                (**self).core_mut()
            }
            fn bounds(&self) -> Rect {
                (**self).bounds()
            }
            fn set_bounds(&mut self, bounds: Rect) {
                (**self).set_bounds(bounds)
            }
            fn draw(&mut self, terminal: &mut Terminal) {
                (**self).draw(terminal)
            }
            fn handle_event(&mut self, event: &mut Event) {
                (**self).handle_event(event)
            }
            fn can_focus(&self) -> bool {
                (**self).can_focus()
            }
            fn set_focus(&mut self, focused: bool) {
                (**self).set_focus(focused)
            }
            fn window_number(&self) -> Option<u8> {
                (**self).window_number()
            }
            fn options(&self) -> Options {
                (**self).options()
            }
            fn set_options(&mut self, options: Options) {
                (**self).set_options(options)
            }
            fn state(&self) -> StateFlags {
                (**self).state()
            }
            fn set_state(&mut self, state: StateFlags) {
                (**self).set_state(state)
            }
            fn grow_mode(&self) -> crate::core::state::GrowFlags {
                (**self).grow_mode()
            }
            fn set_grow_mode(&mut self, grow_mode: crate::core::state::GrowFlags) {
                (**self).set_grow_mode(grow_mode)
            }
            fn update_cursor(&self, terminal: &mut Terminal) {
                (**self).update_cursor(terminal)
            }
            fn zoom(&mut self, max_bounds: Rect) {
                (**self).zoom(max_bounds)
            }
            fn valid(&mut self, command: crate::core::command::CommandId) -> bool {
                (**self).valid(command)
            }
            fn as_any(&self) -> &dyn std::any::Any {
                (**self).as_any()
            }
            fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
                (**self).as_any_mut()
            }
            fn as_group(&self) -> Option<&dyn crate::views::group::GroupLike> {
                (**self).as_group()
            }
            fn as_group_mut(&mut self) -> Option<&mut dyn crate::views::group::GroupLike> {
                (**self).as_group_mut()
            }
            fn get_redraw_union(&self) -> Option<Rect> {
                (**self).get_redraw_union()
            }
            fn clear_move_tracking(&mut self) {
                (**self).clear_move_tracking()
            }
            fn label_link(&self) -> Option<ViewId> {
                (**self).label_link()
            }
            fn focus_on_hotkey(&self) -> bool {
                (**self).focus_on_hotkey()
            }
            fn watches_pointer(&self) -> bool {
                (**self).watches_pointer()
            }
            fn init_after_add(&mut self) {
                (**self).init_after_add()
            }
            fn constrain_to_parent_bounds(&mut self) {
                (**self).constrain_to_parent_bounds()
            }
            fn set_palette_chain(
                &mut self,
                node: Option<crate::core::palette_chain::PaletteChainNode>,
            ) {
                (**self).set_palette_chain(node)
            }
            fn get_palette_chain(&self) -> Option<&crate::core::palette_chain::PaletteChainNode> {
                (**self).get_palette_chain()
            }
            fn set_owner_extent(&mut self, extent: Rect) {
                (**self).set_owner_extent(extent)
            }
            fn get_palette(&self) -> Option<crate::core::palette::Palette> {
                (**self).get_palette()
            }
            fn idle(&mut self) {
                (**self).idle()
            }
        }
    };
}

forward_view_through_box!(Box<T>);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::draw::Cell;
    use crate::core::palette::TvColor;

    /// Fills the terminal, draws the shadow of `bounds` and tells which cells changed.
    fn shaded_cells(bounds: Rect) -> Vec<(i16, i16)> {
        let mut terminal = crate::test_util::test_terminal(20, 8);
        let ground = Cell::new('.', Attr::new(TvColor::LightGray, TvColor::Blue));
        for y in 0..8 {
            for x in 0..20 {
                terminal.write_cell(x, y, ground);
            }
        }
        draw_shadow_bounds(&mut terminal, bounds);
        (0..8)
            .flat_map(|y| (0..20).map(move |x| (x, y)))
            .filter(|&(x, y)| terminal.read_cell(x, y) != Some(ground))
            .collect()
    }

    /// The bottom part of the shadow has a negative width when the view is
    /// narrower than its shadow; it was used as a buffer size.
    #[test]
    fn a_view_narrower_than_its_shadow_has_only_the_right_part() {
        let (wide, high) = shadow_size();
        for width in 0..=wide {
            let bounds = Rect::new(4, 2, 4 + width, 5);
            let expected: Vec<_> = (2 + high..5 + high)
                .flat_map(|y| (4 + width..4 + width + wide).map(move |x| (x, y)))
                .collect();
            assert_eq!(shaded_cells(bounds), expected, "width {width}");
        }
    }

    #[test]
    fn a_shadow_lies_to_the_right_and_below() {
        let (wide, high) = shadow_size();
        let cells = shaded_cells(Rect::new(4, 2, 10, 5));
        assert!(cells.contains(&(10, 2 + high)) && cells.contains(&(9 + wide, 5)));
        assert!(cells.contains(&(4 + wide, 5)) && cells.contains(&(9, 5)));
        assert!(!cells.contains(&(3 + wide, 5)) && !cells.contains(&(10, 1 + high)));
    }

    #[test]
    fn every_view_in_a_group_can_be_downcast_without_panicking() {
        use crate::views::button::Button;
        use crate::views::group::{Group, GroupLike};
        use crate::views::static_text::StaticText;
        let mut g = Group::new(Rect::new(0, 0, 40, 10));
        g.add(Button::new(Rect::new(0, 0, 10, 2), "ok", 1, true));
        g.add(StaticText::new(Rect::new(0, 3, 10, 4), "hi"));
        for i in 0..g.len() {
            let _ = g.child_at(i).as_any(); // would have panicked with the old default
        }
        assert!(g.child_at(0).as_any().downcast_ref::<Button>().is_some());
    }

    #[test]
    fn extent_is_the_view_s_own_rectangle_at_the_origin() {
        struct Probe(ViewCore);
        impl View for Probe {
            fn core(&self) -> &ViewCore {
                &self.0
            }
            fn core_mut(&mut self) -> &mut ViewCore {
                &mut self.0
            }
            fn draw(&mut self, _t: &mut Terminal) {}
            fn handle_event(&mut self, _e: &mut Event) {}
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
        let v = Probe(ViewCore::new(Rect::new(5, 7, 15, 10)));
        assert_eq!(v.extent(), Rect::new(0, 0, 10, 3));
        // one hop between the view's space and its owner's
        assert_eq!(v.make_global(1, 1), (6, 8));
        assert_eq!(v.make_local(6, 8), (1, 1));
    }

    #[test]
    fn accessors_read_and_write_the_core() {
        struct Probe(ViewCore);
        impl View for Probe {
            fn core(&self) -> &ViewCore {
                &self.0
            }
            fn core_mut(&mut self) -> &mut ViewCore {
                &mut self.0
            }
            fn draw(&mut self, _t: &mut Terminal) {}
            fn handle_event(&mut self, _e: &mut Event) {}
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
        let mut p = Probe(ViewCore::new(Rect::new(1, 2, 3, 4)));
        assert_eq!(p.bounds(), Rect::new(1, 2, 3, 4));
        p.set_state(State::FOCUSED);
        assert!(p.is_focused());
        p.set_options(Options::from_bits(0x0004));
        assert_eq!(p.options(), Options::from_bits(0x0004));
        p.set_bounds(Rect::new(0, 0, 8, 8));
        assert_eq!(p.core().bounds, Rect::new(0, 0, 8, 8));
    }

    #[test]
    fn a_shadow_attribute_replaces_the_darkening() {
        let look = |shadow: Option<Attr>| {
            let mut terminal = crate::test_util::test_terminal(20, 8);
            let ground = Cell::new('.', Attr::new(TvColor::LightGray, TvColor::Blue));
            for y in 0..8 {
                for x in 0..20 {
                    terminal.write_cell(x, y, ground);
                }
            }
            set_shadow_attr(shadow);
            draw_shadow_bounds(&mut terminal, Rect::new(4, 2, 10, 5));
            set_shadow_attr(None);
            let (wide, _) = shadow_size();
            [(10, 4), (4 + wide, 5), (1, 1)].map(|(x, y)| terminal.read_cell(x, y).unwrap())
        };
        let ground = Attr::new(TvColor::LightGray, TvColor::Blue);
        let attr = Attr::new(TvColor::DarkGray, TvColor::Rgb { r: 1, g: 2, b: 3 });
        assert_eq!(
            look(None).map(|c| c.attr),
            [ground.darken(0.5), ground.darken(0.5), ground]
        );
        assert_eq!(look(Some(attr)).map(|c| c.attr), [attr, attr, ground]);
        assert_eq!(look(Some(attr)).map(|c| c.ch), ['.'; 3], "the text stays");
    }
}
