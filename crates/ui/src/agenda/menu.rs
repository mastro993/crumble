//! The context menu of an Agenda row that has a Note: Open folder, which shows the Note's folder
//! in Finder with its audio selected, and Delete note, which asks first.

use super::rows;
use crate::crumble::Crumble;
use crate::icons;
use crate::shell::{OpenDialog, OpenMenu};
use crumble_calendar::agenda::Row;
use crumble_notes::{FolderEntry, NoteId};
use crumble_theme::{Surfaces, kit};
use rune::{El, PointerPress, Tx, el, row};
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, MenuItem, context_menu};

/// Key of the row's context menu.
pub(crate) const MENU_KEY: &str = "agenda-row-menu";
/// Key of the dialog that asks before a Note is deleted.
pub(crate) const DIALOG_KEY: &str = "agenda-delete-note";
pub(crate) const OPEN_FOLDER_KEY: &str = "agenda-open-folder";
pub(crate) const DELETE_KEY: &str = "agenda-delete-note-item";
pub(crate) const CONFIRM_KEY: &str = "agenda-delete-note-confirm";
pub(crate) const CANCEL_KEY: &str = "agenda-delete-note-cancel";

impl Crumble {
    /// Opens the context menu of `row` at `at`, when it is a Quick note's or an Event's that
    /// has a Note; an Event without one has none. The row is not selected.
    pub(crate) fn open_agenda_row_menu(&mut self, row: &Row, at: PointerPress) {
        let (Some(key), Some(note)) = (rows::key(row), self.row_note(row)) else {
            return;
        };
        self.shell.menu = Some(OpenMenu::AgendaRow { row: key, note, at });
    }

    /// The Note of `row`: its Quick note, or its Event occurrence's Note, if it has one. A
    /// failed read is logged.
    fn row_note(&mut self, row: &Row) -> Option<NoteId> {
        match row {
            Row::QuickNote(listed) => self
                .agenda
                .rows_quick_note(&listed.id)
                .map(|note| note.id.clone()),
            Row::Event(event) | Row::Current(event) => self
                .notes
                .for_event(event)
                .inspect_err(|error| eprintln!("Could not read the Event's Note: {error}"))
                .ok()
                .flatten()
                .map(|note| note.id),
            _ => None,
        }
    }

    /// Shows the folder of the Note `id` in Finder, its first audio file selected, or opens it
    /// empty when the Note has none; a failure is logged and says so in a toast.
    fn show_note_folder(&mut self, id: &NoteId, tx: &mut Tx) {
        let shown = match self.notes.folder_entry(id) {
            Ok(FolderEntry::File(file)) => tx.reveal_path(&file).map_err(|e| e.to_string()),
            Ok(FolderEntry::Folder(folder)) => tx.open_path(&folder).map_err(|e| e.to_string()),
            Err(error) => Err(error.to_string()),
        };
        if let Err(error) = shown {
            eprintln!("Could not open the Note's folder: {error}");
            self.shell
                .show_toast("Couldn't open the folder", tx.wall_time());
        }
    }

    /// Deletes the Note `id` with its Memo and Recording, then drops its row; a failure is
    /// logged and says so in a toast.
    fn delete_note(&mut self, id: &NoteId, tx: &mut Tx) {
        match self.notes.delete(id, tx.wall_time().into()) {
            Ok(()) => self.agenda.note_deleted(id),
            Err(error) => {
                eprintln!("Could not delete the Note: {error}");
                self.shell
                    .show_toast("Couldn't delete the note", tx.wall_time());
            }
        }
    }
}

/// The row menu and the delete dialog, in the overlay `layer`, while open.
pub(crate) fn overlays(s: &Crumble, ui: &Surfaces, layer: &mut Vec<El>) {
    let k = kit(ui.dark);
    if let Some(OpenMenu::AgendaRow { row: key, note, at }) = &s.shell.menu {
        let (open, delete) = (note.clone(), note.clone());
        context_menu(MENU_KEY, el(), Some(*at))
            .item(
                MenuItem::new("Open folder")
                    .key(OPEN_FOLDER_KEY)
                    .icon(&icons::FOLDER)
                    .on_select_tx(move |s: &mut Crumble, tx: &mut Tx| {
                        s.shell.menu = None;
                        s.show_note_folder(&open, tx);
                    }),
            )
            .separator()
            .item(
                MenuItem::new("Delete note")
                    .key(DELETE_KEY)
                    .icon(&icons::DELETE)
                    .danger(true)
                    .on_select(move |s: &mut Crumble| {
                        s.shell.menu = None;
                        s.shell.dialog = Some(OpenDialog::DeleteNote(delete.clone()));
                    }),
            )
            .focus_return(format!("{key}/card"))
            .on_close(|s: &mut Crumble| s.shell.menu = None)
            .build(k, layer);
    }
    if let Some(OpenDialog::DeleteNote(note)) = &s.shell.dialog {
        let id = note.clone();
        let cancel = Button::new("Cancel")
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .on_press(|s: &mut Crumble| s.shell.dialog = None)
            .build(k)
            .key(CANCEL_KEY);
        let confirm = Button::new("Delete")
            .variant(ButtonVariant::Danger)
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut Crumble, tx: &mut Tx| {
                s.shell.dialog = None;
                s.delete_note(&id, tx);
            })
            .build(k)
            .key(CONFIRM_KEY);
        Dialog::alert(DIALOG_KEY, "Delete this note?")
            .description("Its title, Memo and Recording are deleted. This can't be undone.")
            .fit()
            .close_button(false)
            .footer(row().gap(8.0).justify_end().child(cancel).child(confirm))
            .open(true)
            .on_close(|s: &mut Crumble| s.shell.dialog = None)
            .build(k, layer);
    }
}
