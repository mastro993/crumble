//! The Note actions in the page header: a "…" button opening a menu with Delete note, which asks
//! first, and the question closing the window asks while a title or Memo cannot be saved.

use crate::crumble::Crumble;
use crate::icons;
use crate::shell::{OpenDialog, OpenMenu};
use crumble_theme::{Surfaces, kit};
use rune::{CloseResponse, El, Tx, row};
use rune_kit::{
    Button, ButtonVariant, ControlSize, Dialog, IconButton, IconButtonVariant, Menu, MenuItem,
    Placement,
};

/// Key of the Note actions menu; its button is `{MENU_KEY}-trigger`.
pub(crate) const MENU_KEY: &str = "note-actions";
pub(crate) const DELETE_KEY: &str = "note-delete";
/// Key of the question closing the window asks.
pub(crate) const CLOSE_DIALOG_KEY: &str = "note-close-unsaved";
pub(crate) const CLOSE_CONFIRM_KEY: &str = "note-close-unsaved-confirm";
pub(crate) const CLOSE_CANCEL_KEY: &str = "note-close-unsaved-cancel";

impl Crumble {
    /// Opens the Note actions menu, or closes it.
    fn toggle_note_actions(&mut self) {
        self.shell.menu = match self.shell.menu {
            Some(OpenMenu::NoteActions) => None,
            _ => Some(OpenMenu::NoteActions),
        };
    }

    /// Saves the shown Note before the app quits or the window closes.
    pub(crate) fn save_before_quit(&mut self, tx: &mut Tx) {
        self.save_note(tx.wall_time().into());
    }

    /// `App::on_close_request`: saves the shown Note and lets the window close, unless a title
    /// or Memo still fails to save, which it asks about first. Quitting does not ask.
    pub(crate) fn request_close(&mut self, tx: &mut Tx) -> CloseResponse {
        self.save_before_quit(tx);
        if self.note.has_unsaved() {
            self.shell.dialog = Some(OpenDialog::CloseWithoutSaving);
            CloseResponse::Defer
        } else {
            CloseResponse::Close
        }
    }
}

/// The Note actions button with its menu, in the overlay `layer` while open; `None` while there
/// is no Note, as the card then offers New note itself.
pub(crate) fn header_button(s: &Crumble, ui: &Surfaces, layer: &mut Vec<El>) -> Option<El> {
    let note = s.note.shown()?.clone();
    let k = kit(ui.dark);
    let trigger = IconButton::new(&icons::MORE)
        .variant(IconButtonVariant::GhostMuted)
        .label("Note actions")
        .help("Note actions")
        .side(28.0)
        .on_press(|s: &mut Crumble| s.toggle_note_actions())
        .build(k);
    // Units that add Transcripts and Summaries add their entries above Delete note.
    let menu = Menu::new(MENU_KEY)
        .trigger(trigger)
        .placement(Placement::BottomEnd)
        .open(matches!(s.shell.menu, Some(OpenMenu::NoteActions)))
        .item(
            MenuItem::new("Delete note")
                .key(DELETE_KEY)
                .icon(&icons::DELETE)
                .danger(true)
                .on_select(move |s: &mut Crumble| {
                    s.shell.menu = None;
                    s.shell.dialog = Some(OpenDialog::DeleteNote(note.clone()));
                }),
        )
        .on_close(|s: &mut Crumble| s.shell.menu = None)
        .build(k, layer);
    Some(menu.no_window_drag())
}

/// The question closing the window asks, in the overlay `layer`, while open.
pub(crate) fn overlays(s: &Crumble, ui: &Surfaces, layer: &mut Vec<El>) {
    if !matches!(s.shell.dialog, Some(OpenDialog::CloseWithoutSaving)) {
        return;
    }
    let k = kit(ui.dark);
    let cancel = Button::new("Cancel")
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Small)
        .on_press(|s: &mut Crumble| s.shell.dialog = None)
        .build(k)
        .key(CLOSE_CANCEL_KEY);
    let close = Button::new("Close")
        .variant(ButtonVariant::Danger)
        .control_size(ControlSize::Small)
        .on_press(|s: &mut Crumble, tx: &mut Tx| {
            s.shell.dialog = None;
            // Closing this way is not asked about again.
            tx.close_window();
        })
        .build(k)
        .key(CLOSE_CONFIRM_KEY);
    Dialog::alert(CLOSE_DIALOG_KEY, "Close without saving?")
        .description("Some notes couldn't be saved. Closing loses their changes.")
        .fit()
        .close_button(false)
        .footer(row().gap(8.0).justify_end().child(cancel).child(close))
        .open(true)
        .on_close(|s: &mut Crumble| s.shell.dialog = None)
        .build(k, layer);
}
