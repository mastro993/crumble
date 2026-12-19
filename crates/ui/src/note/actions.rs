//! The Note actions in the page header: a "…" button opening a menu with Delete recording, when
//! the Note has a finished one, and Delete note, which each ask first, and the question closing
//! the window asks while a title or Memo cannot be saved.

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
/// Key of the "…" button itself, inside the menu's wrapper.
pub(crate) const BUTTON_KEY: &str = "note-actions-button";
pub(crate) const DELETE_KEY: &str = "note-delete";
pub(crate) const DELETE_RECORDING_KEY: &str = "note-delete-recording";
/// Key of the question Delete recording asks.
pub(crate) const DELETE_RECORDING_DIALOG_KEY: &str = "note-delete-recording-dialog";
pub(crate) const DELETE_RECORDING_CONFIRM_KEY: &str = "note-delete-recording-confirm";
pub(crate) const DELETE_RECORDING_CANCEL_KEY: &str = "note-delete-recording-cancel";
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

    /// Saves the shown Note and stops a running Recording before the app quits. The next launch
    /// transcribes it with a local Model; a remote one waits to be asked.
    pub(crate) fn save_before_quit(&mut self, tx: &mut Tx) {
        self.save_note(tx.wall_time().into());
        self.stop_recording(tx.wall_time());
    }

    /// `App::on_close_request`: saves the shown Note and lets the window close, stopping a
    /// running Recording, unless a title or Memo still fails to save, which it asks about first.
    /// Quitting does not ask.
    pub(crate) fn request_close(&mut self, tx: &mut Tx) -> CloseResponse {
        self.save_note(tx.wall_time().into());
        if self.note.has_unsaved() {
            self.shell.dialog = Some(OpenDialog::CloseWithoutSaving);
            CloseResponse::Defer
        } else {
            self.stop_recording(tx.wall_time());
            CloseResponse::Close
        }
    }

    /// Close without saving, which the question closing the window asks: stops a running
    /// Recording, then closes without asking again.
    fn close_without_saving(&mut self, tx: &mut Tx) {
        self.shell.dialog = None;
        self.stop_recording(tx.wall_time());
        tx.close_window();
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
        .build(k)
        // The menu's own key sits on its wrapper, which `rune inspect action` cannot press.
        .key(BUTTON_KEY);
    // Units that add Transcripts and Summaries add their entries above Delete recording.
    let recorded = s
        .note
        .shown_note()
        .is_some_and(|shown| shown.recording.is_some())
        && !s.recording.is_recording(&note);
    let mut menu = Menu::new(MENU_KEY)
        .trigger(trigger)
        .placement(Placement::BottomEnd)
        .open(matches!(s.shell.menu, Some(OpenMenu::NoteActions)));
    if recorded {
        let recording = note.clone();
        menu = menu.item(
            MenuItem::new("Delete recording")
                .key(DELETE_RECORDING_KEY)
                .icon(&icons::DELETE)
                .danger(true)
                .on_select(move |s: &mut Crumble| {
                    s.shell.menu = None;
                    s.shell.dialog = Some(OpenDialog::DeleteRecording(recording.clone()));
                }),
        );
    }
    let menu = menu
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

/// The questions Delete recording and closing the window ask, in the overlay `layer`, while open.
pub(crate) fn overlays(s: &Crumble, ui: &Surfaces, layer: &mut Vec<El>) {
    let k = kit(ui.dark);
    if let Some(OpenDialog::DeleteRecording(note)) = &s.shell.dialog {
        let id = note.clone();
        let cancel = Button::new("Cancel")
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .on_press(|s: &mut Crumble| s.shell.dialog = None)
            .build(k)
            .key(DELETE_RECORDING_CANCEL_KEY);
        let confirm = Button::new("Delete")
            .variant(ButtonVariant::Danger)
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut Crumble, tx: &mut Tx| {
                s.shell.dialog = None;
                s.delete_recording(&id, tx);
            })
            .build(k)
            .key(DELETE_RECORDING_CONFIRM_KEY);
        Dialog::alert(DELETE_RECORDING_DIALOG_KEY, "Delete this recording?")
            .description("Its audio is deleted from this Mac. This can't be undone.")
            .fit()
            .close_button(false)
            .footer(row().gap(8.0).justify_end().child(cancel).child(confirm))
            .open(true)
            .on_close(|s: &mut Crumble| s.shell.dialog = None)
            .build(k, layer);
    }
    if !matches!(s.shell.dialog, Some(OpenDialog::CloseWithoutSaving)) {
        return;
    }
    let cancel = Button::new("Cancel")
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Small)
        .on_press(|s: &mut Crumble| s.shell.dialog = None)
        .build(k)
        .key(CLOSE_CANCEL_KEY);
    let close = Button::new("Close")
        .variant(ButtonVariant::Danger)
        .control_size(ControlSize::Small)
        // Closing this way is not asked about again.
        .on_press(Crumble::close_without_saving)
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
