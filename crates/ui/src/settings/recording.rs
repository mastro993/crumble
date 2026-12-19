//! Recording: whether a meeting's start suggests a Recording.

use super::form::{card, hint, setting_row};
use crate::crumble::Crumble;
use crumble_notify::Status;
use crumble_theme::Surfaces;
use rune::El;
use rune_kit::{Button, ButtonVariant, Kit, Switch};

/// Where System Settings shows Crumble's notifications.
const NOTIFICATIONS_URL: &str =
    "x-apple.systempreferences:com.apple.Notifications-Settings.extension";

/// The Recording section's cards.
pub(super) fn view(s: &Crumble, k: &Kit, ui: &Surfaces) -> Vec<El> {
    let on = s.store.suggests_recording();
    let switch = Switch::new(on)
        .label("Suggest recording when a meeting starts")
        .hide_label()
        .on_toggle(|s: &mut Crumble| {
            let on = s.store.suggests_recording();
            s.store.set_suggests_recording(!on);
        })
        .build(k)
        .key("settings-suggest-recording");
    let mut rows = vec![setting_row(
        k,
        ui,
        "settings-suggest-row",
        "Suggest recording when a meeting starts",
        switch,
    )];
    if on && s.settings.notifications == Some(Status::Denied) {
        rows.push(
            rune::row()
                .key("settings-notifications-off")
                .w_full()
                .px(super::form::ROW_PADDING)
                .py(super::form::ROW_PADDING)
                .gap(8.0)
                .center_y()
                .child(
                    hint(
                        k,
                        ui,
                        "settings-notifications-text",
                        "Notifications are off for Crumble in System Settings.",
                    )
                    .grow(1.0),
                )
                .child(
                    Button::new("Open System Settings")
                        .variant(ButtonVariant::Ghost)
                        .on_press(|_: &mut Crumble, tx: &mut rune::Tx| {
                            let _ = tx.open_url(NOTIFICATIONS_URL);
                        })
                        .build(k)
                        .key("settings-open-notifications"),
                ),
        );
    }
    vec![card(ui, "settings-recording-card", rows)]
}
