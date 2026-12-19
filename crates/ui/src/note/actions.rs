//! The Note actions in the page header: a "…" button opening a menu with Transcribe again with…
//! and Delete recording, when the Note has a finished Recording, Summarize again with…, when it
//! has a Transcript with speech, and Delete note, which the deletes and a replaced Transcript ask
//! about first, and the question closing the window asks while a title or Memo cannot be saved.

use crate::crumble::Crumble;
use crate::icons;
use crate::shell::{OpenDialog, OpenMenu};
use crumble_notes::Note;
use crumble_remote::{Job, Provider};
use crumble_theme::{Surfaces, kit};
use rune::{CloseResponse, El, Tx, row};
use rune_kit::{
    Button, ButtonVariant, ControlSize, Dialog, IconButton, IconButtonVariant, Menu, MenuEntry,
    MenuItem, Placement,
};

/// Key of the Note actions menu; its button is `{MENU_KEY}-trigger`.
pub(crate) const MENU_KEY: &str = "note-actions";
/// Key of the "…" button itself, inside the menu's wrapper.
pub(crate) const BUTTON_KEY: &str = "note-actions-button";
pub(crate) const DELETE_KEY: &str = "note-delete";
/// Keys of the submenus of Providers, and of a Provider's row in them: `note-transcribe-apple`.
pub(crate) const TRANSCRIBE_KEY: &str = "note-transcribe";
pub(crate) const SUMMARIZE_KEY: &str = "note-summarize";
pub(crate) const DELETE_RECORDING_KEY: &str = "note-delete-recording";
/// Key of the question Delete recording asks.
pub(crate) const DELETE_RECORDING_DIALOG_KEY: &str = "note-delete-recording-dialog";
pub(crate) const DELETE_RECORDING_CONFIRM_KEY: &str = "note-delete-recording-confirm";
pub(crate) const DELETE_RECORDING_CANCEL_KEY: &str = "note-delete-recording-cancel";
/// Key of the question closing the window asks.
pub(crate) const CLOSE_DIALOG_KEY: &str = "note-close-unsaved";
pub(crate) const CLOSE_CONFIRM_KEY: &str = "note-close-unsaved-confirm";
pub(crate) const CLOSE_CANCEL_KEY: &str = "note-close-unsaved-cancel";

/// The submenu of Providers that is open, if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Submenu {
    Transcribe,
    Summarize,
}

impl Crumble {
    /// Opens the Note actions menu, or closes it.
    fn toggle_note_actions(&mut self) {
        self.note.submenu = None;
        self.shell.menu = match self.shell.menu {
            Some(OpenMenu::NoteActions) => None,
            _ => Some(OpenMenu::NoteActions),
        };
    }

    /// Keeps which submenu the menu opened or closed.
    fn set_submenu(&mut self, submenu: Submenu, open: bool) {
        if open {
            self.note.submenu = Some(submenu);
        } else if self.note.submenu == Some(submenu) {
            self.note.submenu = None;
        }
    }

    /// Saves the shown Note and stops a running Recording before the app quits. Such a
    /// Recording is not transcribed: the user asks for it from its Transcript tab.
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
    let recorded = s
        .note
        .shown_note()
        .is_some_and(|shown| shown.recording.is_some())
        && !s.recording.is_recording(&note);
    let mut menu = Menu::new(MENU_KEY)
        .trigger(trigger)
        .placement(Placement::BottomEnd)
        .open(matches!(s.shell.menu, Some(OpenMenu::NoteActions)));
    if let Some(shown) = s.note.shown_note() {
        if let Some(item) = recorded.then(|| transcribe_item(s, shown)).flatten() {
            menu = menu.item(item);
        }
        if let Some(item) = summarize_item(s, shown) {
            menu = menu.item(item);
        }
    }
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

/// The Providers `job` lists in a submenu, in Crumble's order, each ready for it; the one that
/// made the Note's current result checked, and picking one calling `pick`.
fn provider_entries(
    s: &Crumble,
    job: Job,
    made_by: Option<&str>,
    key: &str,
    pick: impl Fn(Provider) -> Box<dyn Fn(&mut Crumble)>,
) -> Vec<MenuEntry> {
    (Provider::ALL.into_iter())
        .filter(|&provider| s.ready_for(provider, job))
        .map(|provider| {
            let name = match job {
                Job::Transcription => s.transcriber_name(provider),
                _ => provider.name().to_owned(),
            };
            let on_select = pick(provider);
            MenuEntry::item(
                MenuItem::new(name)
                    .key(format!("{key}-{}", provider.id()))
                    .checked(made_by == Some(provider.id()))
                    .on_select(move |s: &mut Crumble| {
                        s.shell.menu = None;
                        s.note.submenu = None;
                        on_select(s);
                    }),
            )
        })
        .collect()
}

/// "Transcribe again with…", or "Transcribe with…" before there is a Transcript: a submenu of
/// the Providers ready to transcribe, the one that made the Transcript checked. Picking one is
/// the Note's own choice over Settings'. `None` while its Transcript is being made or its length
/// is not stored.
fn transcribe_item(s: &Crumble, note: &Note) -> Option<MenuItem> {
    if s.transcription.busy(&note.id) || s.note.has_unsaved_recording(&note.id) {
        return None;
    }
    let made_by = note
        .transcript
        .as_ref()
        .map(|transcript| transcript.provider.as_str());
    let id = note.id.clone();
    let entries = provider_entries(
        s,
        Job::Transcription,
        made_by,
        TRANSCRIBE_KEY,
        move |provider| {
            let id = id.clone();
            Box::new(move |s: &mut Crumble| s.transcribe_again(id.clone(), provider))
        },
    );
    let label = if made_by.is_some() {
        "Transcribe again with…"
    } else {
        "Transcribe with…"
    };
    Some(submenu_item(
        s,
        label,
        TRANSCRIBE_KEY,
        Submenu::Transcribe,
        entries,
    ))
}

/// "Summarize again with…", or "Summarize with…" before there is a Summary: a submenu of the
/// Providers ready to summarize, the one that made the Summary checked. `None` while the Note's
/// Transcript has no speech or its Summary is being made, and when no Provider is ready.
fn summarize_item(s: &Crumble, note: &Note) -> Option<MenuItem> {
    if note.transcript.is_none() || !s.spoken() || s.summarization.busy(&note.id) {
        return None;
    }
    let made_by = note
        .summary
        .as_ref()
        .map(|summary| summary.provider.as_str());
    let id = note.id.clone();
    let entries = provider_entries(s, Job::Summary, made_by, SUMMARIZE_KEY, move |provider| {
        let id = id.clone();
        Box::new(move |s: &mut Crumble| s.summarize(id.clone(), Some(provider)))
    });
    if entries.is_empty() {
        return None;
    }
    let label = if made_by.is_some() {
        "Summarize again with…"
    } else {
        "Summarize with…"
    };
    Some(submenu_item(
        s,
        label,
        SUMMARIZE_KEY,
        Submenu::Summarize,
        entries,
    ))
}

fn submenu_item(
    s: &Crumble,
    label: &str,
    key: &str,
    which: Submenu,
    entries: Vec<MenuEntry>,
) -> MenuItem {
    MenuItem::new(label)
        .key(key)
        .icon(&icons::REFRESH)
        .submenu(entries, s.note.submenu == Some(which))
        .on_submenu(move |s: &mut Crumble, open: bool| s.set_submenu(which, open))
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
