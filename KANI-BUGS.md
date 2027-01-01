# Bugs Found During Kani Formal Verification

This report lists the real bugs and edge cases uncovered while adding Kani (`#[cfg(kani)]` `#[kani::proof]`) harnesses across `turbo-vision`. All panicking/overflow/non-termination bugs listed below have been fixed and verified.

---

## 1. `DrawBuffer::move_buf` — underflow & overflow panic

- **Location:** [src/core/draw.rs](src/core/draw.rs) (`DrawBuffer::move_buf`)
- **Severity:** High (panic on out-of-bounds `pos` or large `count`)
- **Root cause:**
  ```rust
  let end = (pos + count).min(self.data.len()).min(pos + src.len());
  self.data[pos..end].copy_from_slice(&src[..(end - pos)]);
  ```
  - When `pos > self.data.len()`, `end` equals `self.data.len() < pos`, so `end - pos` underflows (and `self.data[pos..end]` panics).
  - When `pos + count` or `pos + src.len()` exceeds `usize::MAX`, addition overflows.
- **Counterexample:** `DrawBuffer::new(4).move_buf(5, &src, 1)` or `DrawBuffer::new(4).move_buf(1, &src, usize::MAX)`.
- **Fix:** Early-return when `pos >= self.data.len()`, then compute `let avail = self.data.len() - pos; let n = count.min(avail).min(src.len());` and copy `self.data[pos..pos + n].copy_from_slice(&src[..n])`.
- **Proof:** `core::draw::verification::proof_move_buf_panic_free`.

---

## 2. `ScrollBar::set_range`, `get_pos`, `get_size` — inverted range & integer overflow

- **Location:** [src/views/scrollbar.rs](src/views/scrollbar.rs) (`ScrollBar::set_range`, `ScrollBar::get_size`, `ScrollBar::get_pos`)
- **Severity:** Medium (invariant violation / panic on wide ranges)
- **Root cause:**
  - `set_range(min_val, max_val)` did not enforce `max_val >= min_val` (unlike `set_params`), allowing `self.min_val > self.max_val`.
  - `get_pos()` computed `self.max_val - self.min_val` and `self.value - self.min_val` in `i32`, which overflows when the range spans negative and positive `i32` values (e.g., `i32::MIN..=i32::MAX`).
  - `get_size()` computed `(self.core.bounds.height() - 2).max(1)` in `i16`, which overflows on extreme `Rect` coordinates.
- **Counterexample:** `bar.set_params(0, i32::MIN, i32::MAX, 1, 1); bar.get_pos();` or `bar.set_range(10, 5);`.
- **Fix:** Clamp `self.max_val = max_val.max(min_val)` in `set_range`, widen `range` and `offset` to `i64` in `get_pos`, and compute `span` in `i32` in `get_size`.
- **Proof:** `views::scrollbar::verification::proof_scrollbar_params_and_pos_invariants`.

---

## 3. `PictureValidator` (`PicMachine` & `syntax_check`) — overflow, infinite loops, and unmatched brackets

- **Location:** [src/views/picture_validator.rs](src/views/picture_validator.rs) (`PicMachine::to_group_end`, `PicMachine::iteration`, `PicMachine::group`, `PicMachine::scan`, `PictureValidator::syntax_check`)
- **Severity:** High (panics and infinite loops on malformed or adversarial picture masks)
- **Bugs found:**
  1. **Unchecked `usize` overflow in `iteration()`:** `itr = itr * 10 + digit` overflows on masks with many digits after `*` (e.g. `"*99999999999999999999#"`).
     - *Fix:* Use `saturating_mul(10).saturating_add(...)`.
  2. **Infinite loop in `to_group_end()`:** When `;` appears at `term_ch - 1`, `*i += 1` inside the match plus `*i += 1` after the match advances `*i` past `term_ch`, so `if *i == term_ch` never triggers.
     - *Fix:* Check `if *i >= term_ch { *i = term_ch; return; }` and clamp `*i = (*i).min(term_ch)`.
  3. **Infinite loop in `iteration()` on zero-width open-ended repetition:** When `itr == 0` (e.g. `*[]` or `*{}`), `self.process(term_ch)` can return `PicResult::Complete` without advancing `self.jndex`, looping forever.
     - *Fix:* Record `prev_j = self.jndex` and break if `self.jndex == prev_j`.
  4. **Unmatched closing brackets accepted by `syntax_check()` & underflow in `group()`:** `syntax_check()` only verified `brk == 0 && brc == 0` at the end of the mask, accepting `"]["` and `"}{"`; it also rejected valid escaped trailing `";;"` while not guarding `i + 1 < pic.len()` on `;`. In `group()`, `term_ch - 1` could underflow if `term_ch == 0`, and `scan()` used `self.index != term_ch` instead of `<`.
     - *Fix:* Reject `brk < 0 || brc < 0` mid-scan, require `i + 1 < pic.len()` for `;`, use `term_ch.saturating_sub(1)` in `group()`, and `self.index < term_ch` in `scan()`.
  5. **`skip_to_comma()` overshooting `term_ch` when `pic[term_ch] == ','` (caught directly by Kani):** After breaking out of the loop at `self.index == term_ch`, `if self.pic_at(self.index) == ','` still executed and incremented `self.index` past `term_ch` whenever a subgroup ended immediately before an outer `,` (e.g. `{a,b},c`).
     - *Fix:* Guard the increment with `if self.index < term_ch && self.pic_at(self.index) == ','`.
- **Proofs:** `views::picture_validator::verification::proof_syntax_check_rejects_unmatched_and_trailing_escape`, `proof_to_group_end_terminates_within_bounds`, and `proof_skip_to_comma_terminates_within_bounds`.

---

## 4. Non-panicking edge case noted (design observation)

- **Location:** [src/terminal/input_parser.rs](src/terminal/input_parser.rs) (`InputParser::parse_mouse_sgr`)
- **Observation:** A syntactically terminated SGR mouse sequence with malformed parameters (e.g. `b"\x1b[<badM"`) returns `None` from `parse_mouse_sgr()`. `InputParser::parse()` treats `None` as "incomplete sequence, wait for more bytes", so the parser stalls until `buffer.len() > MAX_PENDING_SEQUENCE` (64 bytes) before dropping a byte to resynchronize. It does not panic or grow unboundedly, so no behavior change was made, but returning `Some((Event::keyboard(0), end))` when `M`/`m` is already present would resynchronize immediately.

---

## 5. `Spinner::set_step` & `step_down` — panic on `i64::MIN`

- **Location:** [src/views/spinner.rs](src/views/spinner.rs) (`Spinner::set_step`, `Spinner::step_down`)
- **Severity:** Medium (panic on extreme step value)
- **Root cause:** `set_step` computed `step.abs()`, which panics with arithmetic overflow when `step == i64::MIN` (and would also overflow `-self.step` in `step_down`).
- **Counterexample:** `spinner.set_step(i64::MIN)`.
- **Fix:** Use `step.saturating_abs()` so `self.step` is always in `1..=i64::MAX`.
- **Proof:** `views::spinner::verification::proof_spinner_value_always_in_range`.

---

## 6. `ListViewerState` — `visible_rows == 0` overshoot, stale `top_item`, and `usize` overflow

- **Location:** [src/views/list_viewer.rs](src/views/list_viewer.rs) (`ListViewerState::set_range`, `focus_item`, `focus_page_down`)
- **Severity:** Medium (invariant violation / overflow panic)
- **Root cause:**
  - `focus_item(item, 0)` entered `item >= self.top_item + 0` and set `self.top_item = item - 0 + 1`, pushing `top_item` past `item` (and past `range` when `item == range - 1`); `self.top_item + visible_rows` could also overflow `usize`.
  - `set_range(0)` left a stale `self.top_item > 0` instead of resetting `top_item = 0`.
  - `focus_page_down` computed `focused + visible_rows` without saturation.
- **Fix:** Handle `visible_rows == 0` explicitly (`self.top_item = item`), use `saturating_add` in `focus_item` and `focus_page_down`, and reset `self.top_item = 0` when `range == 0` in `set_range`.
- **Proof:** `views::list_viewer::verification::proof_list_viewer_state_invariants`.

---

## 7. `Scroller::max_delta` & `update_scrollbars` — unchecked `i16` subtraction overflow

- **Location:** [src/views/scroller.rs](src/views/scroller.rs) (`Scroller::max_delta`, `Scroller::update_scrollbars`)
- **Severity:** Low (overflow on extreme or inverted `Rect` bounds)
- **Root cause:** `self.limit.x - self.core.bounds.width()` and `bounds.width()` performed unchecked `i16` arithmetic.
- **Fix:** Widen `page_w`/`page_h` and `limit - page` to `i32` and clamp back to `0..=i16::MAX`.
- **Proof:** `views::scroller::verification::proof_scroller_clamping_invariants`.

---

## 8. `Tooltip::popup_area` — underflow, negative `x`, and zero-width extent

- **Location:** [src/views/tooltip.rs](src/views/tooltip.rs) (`Tooltip::popup_area` / `compute_popup_area`)
- **Severity:** Low–Medium (underflow on `target.a.y == i16::MIN`, out-of-extent popup on 0-width bounds or negative `target.a.x`)
- **Root cause:**
  - `hint.target.a.y - 1` could underflow `i16::MIN`.
  - `(width as i16).min(bounds.width()).max(1)` forced `width == 1` even when `bounds.width() <= 0`, and `x + width` could overflow `i16`.
  - Negative `target.a.x` was not clamped to `>= 0`.
- **Fix:** Return `None` when `extent.width_clamped() <= 0 || extent.b.y <= 0`, clamp `x = target.a.x.max(0)`, check `i32::from(x) + i32::from(width) > i32::from(extent.b.x)`, and use `target.a.y.saturating_sub(1)`.
- **Proof:** `views::tooltip::verification::proof_tooltip_popup_area_stays_within_extent`.

---

## 9. `ClusterGroup::move_focus` — unchecked `i32` addition overflow

- **Location:** [src/views/cluster_group.rs](src/views/cluster_group.rs) (`ClusterGroup::move_focus`)
- **Severity:** Low (overflow when `delta == i32::MAX` and `focused_item > 0`)
- **Root cause:** `self.focused_item as i32 + delta` could overflow `i32`.
- **Fix:** Use `(self.focused_item as i32).saturating_add(delta).clamp(0, last)`.
- **Proof:** `views::cluster_group::verification::proof_cluster_check_and_radio_bitmask_invariants`.

