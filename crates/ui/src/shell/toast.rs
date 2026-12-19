//! The one toast the window shows at a time: a short message at the bottom that goes away on its
//! own.

use crate::crumble::Crumble;
use crumble_theme::{Surfaces, kit};
use rune::{Cx, El};
use rune_kit::{Toast, ToastRegion};
use std::time::{Duration, SystemTime};

/// How long a toast stays.
const SHOWN_FOR: Duration = Duration::from_secs(4);
/// Space between a toast and the window's bottom edge.
const BOTTOM_GAP: f32 = 24.0;
const KEY: &str = "toast";

/// A message and when it goes away.
pub(crate) struct Shown {
    pub(crate) message: &'static str,
    until: SystemTime,
}

impl super::Shell {
    /// Shows `message` for a few seconds, in place of any toast that is up.
    pub(crate) fn show_toast(&mut self, message: &'static str, now: SystemTime) {
        self.toast = Some(Shown {
            message,
            until: now + SHOWN_FOR,
        });
    }

    /// Drops the toast once its time is up. True when it went.
    pub(crate) fn expire_toast(&mut self, now: SystemTime) -> bool {
        let over = self.toast.as_ref().is_some_and(|toast| now >= toast.until);
        if over {
            self.toast = None;
        }
        over
    }
}

/// The toast in the overlay `layer`, while there is one; the window wakes when it is due to go.
pub(crate) fn overlay(s: &Crumble, cx: &mut Cx<Crumble>, ui: &Surfaces, layer: &mut Vec<El>) {
    let Some(shown) = &s.shell.toast else {
        return;
    };
    cx.wake_at_wall_time(shown.until);
    let k = kit(ui.dark);
    let toast = Toast::new(KEY, shown.message)
        .closable()
        .on_close(|s: &mut Crumble| s.shell.toast = None)
        .build(k);
    layer.push(
        ToastRegion::new()
            .pin(None, None, None, Some(BOTTOM_GAP))
            .toast(toast)
            .build(k),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::Shell;

    #[test]
    fn a_toast_goes_after_four_seconds_and_a_new_one_replaces_it() {
        let start = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
        let mut shell = Shell::default();
        assert!(!shell.expire_toast(start), "no toast, nothing to drop");
        shell.show_toast("first", start);
        assert!(!shell.expire_toast(start + Duration::from_secs(3)));
        shell.show_toast("second", start + Duration::from_secs(3));
        assert!(!shell.expire_toast(start + Duration::from_secs(5)));
        assert_eq!(
            shell.toast.as_ref().map(|toast| toast.message),
            Some("second")
        );
        assert!(shell.expire_toast(start + Duration::from_secs(7)));
        assert!(shell.toast.is_none());
    }
}
