//! Native macOS notifications (no `osascript` shell-out).

use tracing::debug;

pub fn send(enabled: bool, title: &str, message: &str) {
    if !enabled {
        return;
    }
    if let Err(e) = mac_notification_sys::Notification::new()
        .title(title)
        .message(message)
        .send()
    {
        debug!("notification failed: {e}");
    }
}
