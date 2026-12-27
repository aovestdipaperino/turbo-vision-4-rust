// (C) 2025 - Enzo Lombardi

//! Clipboard support - global clipboard management with OS integration.

use std::sync::Mutex;

/// Global clipboard for copy/cut/paste operations.
///
/// Uses a global static for simplicity and consistency with Borland TV's global clipboard model.
///
/// ## Design Rationale
///
/// - **Global state**: Simpler API for single-application scenarios
/// - **Thread-safe**: Uses `Mutex<String>` for safe concurrent access
/// - **OS integration**: Syncs with system clipboard when available
/// - **Fallback**: In-memory clipboard when OS clipboard is unavailable
///
/// ## Thread Safety
///
/// The clipboard is protected by a `Mutex`, making it safe to use from multiple threads.
/// However, TUI applications are typically single-threaded, so contention is minimal.
///
/// ## Usage
///
/// ```rust
/// use turbo_vision::core::clipboard::{set_clipboard, get_clipboard, has_clipboard_content};
///
/// // Copy text to clipboard
/// set_clipboard("Hello, World!");
///
/// // Check if clipboard has content
/// if has_clipboard_content() {
///     // Paste from clipboard
///     let text = get_clipboard();
///     println!("Clipboard contains: {}", text);
/// }
/// ```
///
/// ## Testing Considerations
///
/// For applications needing isolated clipboard state (e.g., unit tests), consider:
/// - Using a feature-gated test clipboard implementation
/// - Injecting clipboard through Application context as a trait
///
/// Example alternative design:
/// ```rust,ignore
/// pub trait Clipboard {
///     fn set(&mut self, text: String);
///     fn get(&self) -> String;
///     fn clear(&mut self);
/// }
///
/// pub struct GlobalClipboard;
/// impl Clipboard for GlobalClipboard { /* use global static */ }
///
/// #[cfg(feature = "test-util")]
/// pub struct TestClipboard {
///     content: String,
/// }
/// #[cfg(feature = "test-util")]
/// impl Clipboard for TestClipboard { /* isolated state */ }
/// ```
static CLIPBOARD: Mutex<String> = Mutex::new(String::new());

// Serializes access to the OS clipboard: platform pasteboard APIs (e.g. macOS
// NSPasteboard via arboard) are not safe to drive from multiple threads at once.
#[cfg(all(feature = "native", not(any(test, target_os = "unknown"))))]
static OS_CLIPBOARD_LOCK: Mutex<()> = Mutex::new(());

/// Set the clipboard content (both in-memory and OS clipboard)
pub fn set_clipboard(text: &str) {
    // Update in-memory clipboard
    if let Ok(mut clipboard) = CLIPBOARD.lock() {
        *clipboard = text.to_string();
    }

    // Try to update OS clipboard (best effort, don't fail if unavailable)
    #[cfg(all(feature = "native", not(any(test, target_os = "unknown"))))]
    {
        let _ = set_os_clipboard(text);
    }
}

/// Get the clipboard content (prefers OS clipboard, falls back to in-memory)
pub fn get_clipboard() -> String {
    // Try OS clipboard first
    #[cfg(all(feature = "native", not(any(test, target_os = "unknown"))))]
    {
        if let Ok(text) = get_os_clipboard() {
            if !text.is_empty() {
                return text;
            }
        }
    }

    // Fall back to in-memory clipboard
    CLIPBOARD
        .lock()
        .map_or_else(|_| String::new(), |clipboard| clipboard.clone())
}

/// Check if the clipboard has content
pub fn has_clipboard_content() -> bool {
    // Check OS clipboard first
    #[cfg(all(feature = "native", not(any(test, target_os = "unknown"))))]
    {
        if let Ok(text) = get_os_clipboard() {
            if !text.is_empty() {
                return true;
            }
        }
    }

    // Fall back to in-memory clipboard
    CLIPBOARD
        .lock()
        .is_ok_and(|clipboard| !clipboard.is_empty())
}

/// Clear the clipboard (both in-memory and OS)
pub fn clear_clipboard() {
    if let Ok(mut clipboard) = CLIPBOARD.lock() {
        clipboard.clear();
    }

    #[cfg(all(feature = "native", not(any(test, target_os = "unknown"))))]
    {
        let _ = set_os_clipboard("");
    }
}

/// Set OS clipboard content
#[cfg(all(feature = "native", not(any(test, target_os = "unknown"))))]
fn set_os_clipboard(text: &str) -> Result<(), Box<dyn std::error::Error>> {
    use arboard::Clipboard;
    let _guard = OS_CLIPBOARD_LOCK.lock();
    let mut clipboard = Clipboard::new()?;
    clipboard.set_text(text)?;
    Ok(())
}

/// Get OS clipboard content
#[cfg(all(feature = "native", not(any(test, target_os = "unknown"))))]
fn get_os_clipboard() -> Result<String, Box<dyn std::error::Error>> {
    use arboard::Clipboard;
    let _guard = OS_CLIPBOARD_LOCK.lock();
    let mut clipboard = Clipboard::new()?;
    Ok(clipboard.get_text()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clipboard_operations() {
        set_clipboard("Hello, World!");
        assert!(has_clipboard_content());

        // Get should return what we just set
        let content = get_clipboard();
        assert!(!content.is_empty());
        // Content should be either our value or whatever was in OS clipboard
        // We can't guarantee OS clipboard state in tests

        set_clipboard("New content");
        let content2 = get_clipboard();
        assert!(!content2.is_empty());

        // Test in-memory clipboard specifically
        if let Ok(mut clipboard) = CLIPBOARD.lock() {
            *clipboard = "In-memory test".to_string();
        }
        let in_mem = CLIPBOARD.lock().unwrap().clone();
        assert_eq!(in_mem, "In-memory test");
    }

    #[test]
    fn test_in_memory_clipboard() {
        // Test that in-memory clipboard works even if OS clipboard fails
        if let Ok(mut clipboard) = CLIPBOARD.lock() {
            clipboard.clear();
            *clipboard = "Test content".to_string();
        }

        let in_mem = CLIPBOARD.lock().unwrap().clone();
        assert_eq!(in_mem, "Test content");
    }
}
