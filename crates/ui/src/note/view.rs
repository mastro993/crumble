//! The Note detail view, the Agenda page's content area: the Note's title big at the top with
//! when it happened below, then a card holding the tab bar and the tab: the Memo.

use super::subject::Subject;
use super::tabs::NoteTab;
use crate::crumble::Crumble;
use crate::icons;
use crate::recording::controls;
use crate::{summarization, transcription};
use chrono::Local;
use crumble_calendar::events::when_text;
use crumble_theme::{CONTENT_PADDING, SURFACE_RADIUS, Surfaces, kit};
use rune::{Cx, El, ScrollSpec, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, SegmentedControl, TextArea, TextInput};

/// Widest the view grows, so lines of the Memo stay readable.
const MAX_WIDTH: f32 = 720.0;
/// The title's type: large and semibold.
const TITLE: TextStyle = TextStyle::new(24.0, 600.0).lh(32.0);
/// How far rune-kit's input pads its text, which the title is pulled back by so it starts level
/// with the line below it.
const TITLE_INSET: f32 = 8.0;
/// Key of the content area beside the list.
pub(crate) const CONTENT_KEY: &str = "agenda-content";
pub(crate) const TITLE_KEY: &str = "note-title";
pub(crate) const WHEN_KEY: &str = "note-when";
pub(crate) const CARD_KEY: &str = "note-card";
pub(crate) const TABS_KEY: &str = "note-tabs";
pub(crate) const MEMO_KEY: &str = "note-memo";
pub(crate) const EMPTY_KEY: &str = "note-empty";
pub(crate) const NEW_NOTE_KEY: &str = "note-empty-new";
pub(crate) const FAILED_KEY: &str = "note-save-failed";

impl Crumble {
    /// Shows the tab at `index` of the shown Note's tabs, and keeps showing it on other Notes.
    fn pick_note_tab(&mut self, index: usize) {
        let (tabs, _) = self.note_tabs();
        if let Some(tab) = tabs.get(index) {
            self.note.tab = Some(*tab);
        }
    }
}

/// The content area: the shown Note, or nothing while no row is selected.
pub(crate) fn content(s: &Crumble, cx: &mut Cx<Crumble>, ui: &Surfaces) -> El {
    let area = el().key(CONTENT_KEY).grow(1.0).h_full();
    let Some(subject) = &s.note.subject else {
        return area;
    };
    let k = kit(ui.dark);
    let detail = col()
        .w_full()
        .max_w(MAX_WIDTH)
        .gap(16.0)
        .child(
            col().gap(4.0).child(title(s, ui, subject)).child(
                text(when(s, subject))
                    .key(WHEN_KEY)
                    .font(k.ty.text_small)
                    .color(ui.muted),
            ),
        )
        .child(card(s, cx, ui))
        .children(under_card(s, cx, ui));
    area.child(
        col()
            .w_full()
            .h_full()
            .padding(CONTENT_PADDING)
            .scroll(ScrollSpec::default())
            .child(detail),
    )
}

/// Under the card: the silent-track lines while the Note records, then what failed to save and
/// to record.
fn under_card(s: &Crumble, cx: &Cx<Crumble>, ui: &Surfaces) -> Vec<El> {
    let k = kit(ui.dark);
    let Some(note) = s.note.shown_note() else {
        return Vec::new();
    };
    let mut lines = controls::silence_lines(s, cx, ui, note);
    lines.extend(s.note.save_failed.then(|| {
        text("Couldn't save")
            .key(FAILED_KEY)
            .font(k.ty.text_xsmall)
            .color(ui.danger)
    }));
    lines.extend(controls::failed_line(s, ui, note));
    lines
}

/// When the Event happens, or when the Quick note is listed.
fn when(s: &Crumble, subject: &Subject) -> String {
    match subject {
        Subject::Event(event) => when_text(&event.when),
        Subject::QuickNote(_) => s.note.note.as_ref().map_or_else(String::new, |note| {
            note.listed_at()
                .with_timezone(&Local)
                .format("%a %-d %b · %H:%M")
                .to_string()
        }),
    }
}

/// The title, editable in place while there is a Note; an Event with none shows its title as
/// plain text.
fn title(s: &Crumble, ui: &Surfaces, subject: &Subject) -> El {
    let k = kit(ui.dark);
    if !s.note.has_note() {
        return text(subject.placeholder()).font(TITLE).color(ui.ink);
    }
    TextInput::new(&s.note.title)
        .plain()
        .text_style(TITLE)
        .height(TITLE.line_px())
        .width(None)
        .label("Title")
        .placeholder(subject.placeholder())
        .on_edit(|s: &mut Crumble| &mut s.note.title)
        .on_submit(|s: &mut Crumble, tx: &mut Tx| s.save_title(tx.wall_time().into()))
        .build(k)
        .key(TITLE_KEY)
        .ml(-TITLE_INSET)
        .on_focus_within_change(|s: &mut Crumble, focused: bool, tx: &mut Tx| {
            if !focused {
                s.save_title(tx.wall_time().into());
            }
        })
}

/// The card: the tab bar over the tab, or what to do when the Event has no Note.
fn card(s: &Crumble, cx: &mut Cx<Crumble>, ui: &Surfaces) -> El {
    let k = kit(ui.dark);
    let body = if let Some(note) = s.note.shown_note() {
        let (tabs, shown) = s.note_tabs();
        let labels: Vec<&str> = tabs.iter().map(|tab| tab.label()).collect();
        let mut bar = SegmentedControl::new(&labels, tabs.iter().position(|tab| *tab == shown))
            .as_tabs()
            .fit()
            .label("Note")
            .key(TABS_KEY)
            .on_pick(|s: &mut Crumble, index: usize, _: &mut Tx| s.pick_note_tab(index));
        for (index, tab) in tabs.iter().enumerate() {
            bar = bar.segment_key(index, format!("note-tab-{}", tab.label().to_lowercase()));
        }
        col()
            .child(
                row()
                    .px(12.0)
                    .py(8.0)
                    .gap(8.0)
                    .center_y()
                    .child(bar.build(k))
                    .child(el().grow(1.0))
                    .children(controls::card_controls(s, cx, ui, note)),
            )
            .child(el().h(1.0).w_full().fill(ui.edge))
            .child(match shown {
                NoteTab::Memo => memo(s, ui),
                NoteTab::Summary => summarization::view::tab(s, ui, note),
                NoteTab::Transcript => transcription::view::tab(s, ui, note),
            })
    } else {
        col()
            .key(EMPTY_KEY)
            .items_center()
            .gap(12.0)
            .py(40.0)
            .child(text("No note yet").font(k.ty.text_small).color(ui.muted))
            .child(
                row()
                    .gap(8.0)
                    .child(
                        Button::new("New note")
                            .variant(ButtonVariant::Outline)
                            .control_size(ControlSize::Small)
                            .leading(icon(&icons::NOTE_ADD, 14.0).color(ui.ink))
                            .on_press(|s: &mut Crumble, tx: &mut Tx| {
                                s.new_note(false, tx.wall_time().into(), tx)
                            })
                            .build(k)
                            .key(NEW_NOTE_KEY),
                    )
                    .child(controls::empty_record(s, ui)),
            )
    };
    col()
        .key(CARD_KEY)
        .w_full()
        .border(1.0, ui.edge)
        .fill(ui.card)
        .radius(SURFACE_RADIUS)
        .clip_rounded(SURFACE_RADIUS)
        .child(body)
}

/// The Memo field, which grows with its text.
fn memo(s: &Crumble, ui: &Surfaces) -> El {
    TextArea::new(&s.note.memo)
        .plain()
        .label("Memo")
        .placeholder("Write something…")
        .auto_grow(6, 1000)
        .width(None)
        .return_inserts_newline(true)
        .on_edit(|s: &mut Crumble| &mut s.note.memo)
        .on_change(|s: &mut Crumble, tx: &mut Tx| s.memo_changed(tx))
        .build(kit(ui.dark))
        .key(MEMO_KEY)
        .on_focus_within_change(|s: &mut Crumble, focused: bool, tx: &mut Tx| {
            if !focused {
                s.save_memo(tx.wall_time().into());
            }
        })
}
