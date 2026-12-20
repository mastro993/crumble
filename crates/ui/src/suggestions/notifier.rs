//! What reaches macOS's notification center: the permission, posting, and what each answers,
//! and System Settings › Notifications. Fixtures and tests use [`Notifier::Silent`], which posts
//! and opens nothing, so a headless run never shows a notification or asks for permission
//! (ADR 0012).

use crate::crumble::Crumble;
use crumble_notify::{Status, Suggestion};
use rune::AppHandle;

/// Where notifications go: the Mac's notification center, or nowhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Notifier {
    /// `UNUserNotificationCenter`: the live app.
    Mac,
    /// Posts and opens nothing, and reports the permission `Status` it is given.
    Silent(Status),
}

impl Notifier {
    /// Asks macOS for permission to notify, which prompts only the first time; `done` gets
    /// whether notifications may show, on whatever thread macOS answers on.
    fn authorize(self, done: impl FnOnce(bool) + Send + 'static) {
        match self {
            Notifier::Mac => crumble_notify::authorize(done),
            Notifier::Silent(status) => done(status != Status::Denied),
        }
    }

    /// Reads whether notifications may show, without asking; `done` gets it on whatever thread
    /// macOS answers on.
    fn authorization(self, done: impl FnOnce(Status) + Send + 'static) {
        match self {
            Notifier::Mac => crumble_notify::authorization(done),
            Notifier::Silent(status) => done(status),
        }
    }

    fn post(self, suggestion: &Suggestion) {
        if self == Notifier::Mac {
            crumble_notify::post(suggestion);
        }
    }

    /// Opens System Settings › Notifications; a silent notifier opens nothing.
    pub(crate) fn open_system_settings(self) {
        if self == Notifier::Mac {
            crumble_notify::open_system_settings();
        }
    }
}

impl Crumble {
    /// Posts `due`, asking for notifications first; macOS prompts only the first time, so the
    /// prompt comes with the first meeting rather than at launch. Then reads the status again.
    pub(super) fn post_suggestions(&mut self, due: Vec<Suggestion>) {
        let (Some(app), false) = (self.app.clone(), due.is_empty()) else {
            return;
        };
        let notifier = self.suggestions.notifier;
        let posting = app.clone();
        notifier.authorize(move |allowed| {
            posting.update(move |s: &mut Crumble, _| {
                if allowed {
                    for suggestion in &due {
                        s.suggestions.notifier.post(suggestion);
                    }
                    #[cfg(test)]
                    s.suggestions.posted.extend(due);
                }
            });
            read_status(notifier, app);
        });
    }

    /// Reads whether notifications show, as after coming back from System Settings, where the
    /// user may have changed it.
    pub(crate) fn read_notification_status(&mut self) {
        if let Some(app) = self.app.clone() {
            read_status(self.suggestions.notifier, app);
        }
    }
}

/// Reads the notification status through `notifier` and hands it to the window.
fn read_status(notifier: Notifier, app: AppHandle<Crumble>) {
    notifier.authorization(move |status| {
        app.update(move |s: &mut Crumble, _| s.suggestions.status = status);
    });
}
