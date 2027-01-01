// (C) 2025 - Enzo Lombardi

//! Scroller view - scrollable viewport base for text viewers and editors.

use super::scrollbar::ScrollBar;
use super::view::{View, ViewCore};
use crate::core::event::Event;
use crate::core::geometry::{Point, Rect};
use crate::terminal::Terminal;

/// Scroller is a base class for scrollable views.
/// It manages scroll offsets (delta) and content size (limit),
/// and coordinates with horizontal and vertical scrollbars.
pub struct Scroller {
    core: ViewCore,
    delta: Point, // Current scroll offset
    limit: Point, // Maximum scroll range (content size)
    h_scrollbar: Option<Box<ScrollBar>>,
    v_scrollbar: Option<Box<ScrollBar>>,
}

impl Scroller {
    pub fn new(
        bounds: Rect,
        h_scrollbar: Option<Box<ScrollBar>>,
        v_scrollbar: Option<Box<ScrollBar>>,
    ) -> Self {
        let mut scroller = Self {
            core: ViewCore {
                bounds,
                palette_chain: None,
                ..ViewCore::default()
            },
            delta: Point::zero(),
            limit: Point::zero(),
            h_scrollbar,
            v_scrollbar,
        };
        scroller.update_scrollbars();
        scroller
    }

    /// Maximum scroll offset: content size minus one page, never negative.
    fn max_delta(&self) -> Point {
        let page_w = i32::from(self.core.bounds.b.x) - i32::from(self.core.bounds.a.x);
        let page_h = i32::from(self.core.bounds.b.y) - i32::from(self.core.bounds.a.y);
        Point::new(
            (i32::from(self.limit.x) - page_w).clamp(0, i32::from(i16::MAX)) as i16,
            (i32::from(self.limit.y) - page_h).clamp(0, i32::from(i16::MAX)) as i16,
        )
    }

    /// Set the scroll offset
    pub fn scroll_to(&mut self, x: i16, y: i16) {
        let max = self.max_delta();
        self.delta.x = x.max(0).min(max.x);
        self.delta.y = y.max(0).min(max.y);
        self.update_scrollbars();
    }

    /// Set the content size limit (total content width/height in cells).
    ///
    /// Matches Borland `TScroller::setLimit`: the maximum scroll offset becomes
    /// `limit - page`, so the view can't scroll a full page past the end.
    pub fn set_limit(&mut self, x: i16, y: i16) {
        self.limit.x = x.max(0);
        self.limit.y = y.max(0);

        // Adjust delta if it exceeds the new maximum offset
        let max = self.max_delta();
        self.delta.x = self.delta.x.min(max.x);
        self.delta.y = self.delta.y.min(max.y);

        self.update_scrollbars();
    }

    /// Get current scroll offset
    pub fn get_delta(&self) -> Point {
        self.delta
    }

    /// Get content size limit
    pub fn get_limit(&self) -> Point {
        self.limit
    }

    /// Update scrollbar positions to match current delta
    fn update_scrollbars(&mut self) {
        // Matches Borland TScroller::setLimit: the scrollbar's maximum is
        // content size minus one page (you can't scroll a full page past the
        // end) and paging moves size-1 lines so one line of overlap remains
        let page_w = i32::from(self.core.bounds.b.x) - i32::from(self.core.bounds.a.x);
        let page_h = i32::from(self.core.bounds.b.y) - i32::from(self.core.bounds.a.y);

        if let Some(ref mut h_bar) = self.h_scrollbar {
            h_bar.set_params(
                i32::from(self.delta.x),
                0,
                (i32::from(self.limit.x) - page_w).max(0),
                (page_w - 1).max(1),
                1,
            );
        }

        if let Some(ref mut v_bar) = self.v_scrollbar {
            v_bar.set_params(
                i32::from(self.delta.y),
                0,
                (i32::from(self.limit.y) - page_h).max(0),
                (page_h - 1).max(1),
                1,
            );
        }
    }

    /// Draw the scroller (draws scrollbars, subclasses override to draw content)
    pub fn draw_scrollbars(&mut self, terminal: &mut Terminal) {
        if let Some(ref mut h_bar) = self.h_scrollbar {
            crate::views::view::draw_child(terminal, &mut **h_bar);
        }

        if let Some(ref mut v_bar) = self.v_scrollbar {
            crate::views::view::draw_child(terminal, &mut **v_bar);
        }
    }

    /// Handle scrollbar events
    pub fn handle_scrollbar_events(&mut self, event: &mut Event) {
        let old_delta = self.delta;

        // Let scrollbars handle the event
        if let Some(ref mut h_bar) = self.h_scrollbar {
            crate::views::view::dispatch_to_child(&mut **h_bar, event);
            self.delta.x = h_bar.get_value() as i16;
        }

        if let Some(ref mut v_bar) = self.v_scrollbar {
            crate::views::view::dispatch_to_child(&mut **v_bar, event);
            self.delta.y = v_bar.get_value() as i16;
        }

        // If delta changed, the event was handled
        if old_delta != self.delta {
            event.clear();
        }
    }
}

impl View for Scroller {
    fn core(&self) -> &ViewCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut ViewCore {
        &mut self.core
    }

    fn set_bounds(&mut self, bounds: Rect) {
        self.core.bounds = bounds;
        // Children are laid out in this view's own space
        let bounds = self.extent();

        // Update scrollbar positions (they are typically at edges)
        if let Some(ref mut h_bar) = self.h_scrollbar {
            let h_bounds = Rect::new(bounds.a.x, bounds.b.y - 1, bounds.b.x - 1, bounds.b.y);
            h_bar.set_bounds(h_bounds);
        }

        if let Some(ref mut v_bar) = self.v_scrollbar {
            let v_bounds = Rect::new(bounds.b.x - 1, bounds.a.y, bounds.b.x, bounds.b.y - 1);
            v_bar.set_bounds(v_bounds);
        }

        self.update_scrollbars();
    }

    fn draw(&mut self, terminal: &mut Terminal) {
        // Default implementation: draw scrollbars only
        // Subclasses should override this to draw content + scrollbars
        self.draw_scrollbars(terminal);
    }

    fn handle_event(&mut self, event: &mut Event) {
        self.handle_scrollbar_events(event);
    }

    fn get_palette(&self) -> Option<crate::core::palette::Palette> {
        use crate::core::palette::{Palette, palettes};
        Some(Palette::from_slice(palettes::CP_SCROLLER))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// Builder for creating scrollers with a fluent API.
///
/// # Examples
///
/// ```ignore
/// use turbo_vision::views::scroller::ScrollerBuilder;
/// use turbo_vision::views::scrollbar::ScrollBarBuilder;
/// use turbo_vision::core::geometry::Rect;
///
/// // Create a scroller with both scrollbars
/// let v_scrollbar = ScrollBarBuilder::new()
///     .bounds(Rect::new(78, 0, 79, 24))
///     .vertical()
///     .build_boxed();
///
/// let h_scrollbar = ScrollBarBuilder::new()
///     .bounds(Rect::new(0, 24, 78, 25))
///     .horizontal()
///     .build_boxed();
///
/// let scroller = ScrollerBuilder::new()
///     .bounds(Rect::new(0, 0, 79, 25))
///     .v_scrollbar(v_scrollbar)
///     .h_scrollbar(h_scrollbar)
///     .build();
///
/// // Create a scroller with only vertical scrollbar
/// let v_scrollbar = ScrollBarBuilder::new()
///     .bounds(Rect::new(78, 0, 79, 25))
///     .vertical()
///     .build_boxed();
///
/// let scroller = ScrollerBuilder::new()
///     .bounds(Rect::new(0, 0, 79, 25))
///     .v_scrollbar(v_scrollbar)
///     .build();
/// ```
pub struct ScrollerBuilder {
    bounds: Option<Rect>,
    h_scrollbar: Option<Box<ScrollBar>>,
    v_scrollbar: Option<Box<ScrollBar>>,
}

impl ScrollerBuilder {
    /// Creates a new `ScrollerBuilder` with default values.
    pub fn new() -> Self {
        Self {
            bounds: None,
            h_scrollbar: None,
            v_scrollbar: None,
        }
    }

    /// Sets the scroller bounds (required).
    #[must_use]
    pub fn bounds(mut self, bounds: Rect) -> Self {
        self.bounds = Some(bounds);
        self
    }

    /// Sets the horizontal scrollbar (optional).
    #[must_use]
    pub fn h_scrollbar(mut self, scrollbar: Box<ScrollBar>) -> Self {
        self.h_scrollbar = Some(scrollbar);
        self
    }

    /// Sets the vertical scrollbar (optional).
    #[must_use]
    pub fn v_scrollbar(mut self, scrollbar: Box<ScrollBar>) -> Self {
        self.v_scrollbar = Some(scrollbar);
        self
    }

    /// Builds the Scroller.
    ///
    /// # Panics
    ///
    /// Panics if required fields (bounds) are not set.
    pub fn build(self) -> Scroller {
        let bounds = self.bounds.expect("Scroller bounds must be set");
        Scroller::new(bounds, self.h_scrollbar, self.v_scrollbar)
    }

    /// Builds the Scroller as a Box.
    pub fn build_boxed(self) -> Box<Scroller> {
        Box::new(self.build())
    }
}

impl Default for ScrollerBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scroller_scroll_to() {
        let scroller = Scroller::new(Rect::new(0, 0, 80, 25), None, None);
        let mut scroller = scroller;
        scroller.set_limit(100, 100);

        scroller.scroll_to(10, 20);
        assert_eq!(scroller.get_delta(), Point::new(10, 20));

        // Clamps to limit minus one page (80x25 view, 100x100 content):
        // Borland TScroller can't scroll a full page past the end
        scroller.scroll_to(150, 150);
        assert_eq!(scroller.get_delta(), Point::new(20, 75));

        // Test clamping to zero
        scroller.scroll_to(-10, -10);
        assert_eq!(scroller.get_delta(), Point::new(0, 0));
    }

    #[test]
    fn test_scroller_set_limit() {
        let scroller = Scroller::new(Rect::new(0, 0, 80, 25), None, None);
        let mut scroller = scroller;

        // First set a large limit
        scroller.set_limit(200, 100);
        scroller.scroll_to(50, 50);
        assert_eq!(scroller.get_delta(), Point::new(50, 50));

        // Reducing the limit clamps delta to limit - page (80x25 view)
        scroller.set_limit(100, 30);
        assert_eq!(scroller.get_delta(), Point::new(20, 5));
        assert_eq!(scroller.get_limit(), Point::new(100, 30));
    }

    #[test]
    fn test_scroller_builder() {
        let scroller = ScrollerBuilder::new()
            .bounds(Rect::new(0, 0, 80, 25))
            .build();

        assert_eq!(scroller.get_delta(), Point::zero());
        assert_eq!(scroller.get_limit(), Point::zero());
    }
}

#[cfg(kani)]
mod verification {
    use super::*;

    #[kani::proof]
    fn proof_scroller_clamping_invariants() {
        let bounds = Rect::new(kani::any(), kani::any(), kani::any(), kani::any());
        let mut scroller = Scroller::new(bounds, None, None);

        let lim_x: i16 = kani::any();
        let lim_y: i16 = kani::any();
        scroller.set_limit(lim_x, lim_y);
        assert!(scroller.get_limit().x >= 0 && scroller.get_limit().y >= 0);

        let max = scroller.max_delta();
        assert!(max.x >= 0 && max.y >= 0);
        assert!(scroller.get_delta().x >= 0 && scroller.get_delta().x <= max.x);
        assert!(scroller.get_delta().y >= 0 && scroller.get_delta().y <= max.y);

        let sx: i16 = kani::any();
        let sy: i16 = kani::any();
        scroller.scroll_to(sx, sy);
        assert!(scroller.get_delta().x >= 0 && scroller.get_delta().x <= max.x);
        assert!(scroller.get_delta().y >= 0 && scroller.get_delta().y <= max.y);
    }
}
