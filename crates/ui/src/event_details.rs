//! An Event's details: the hover card over its chip on the Calendar page. Read-only, as Crumble
//! never changes Events; a meeting link becomes a Join button while the Event is today and not
//! over.

use crate::crumble::Crumble;
use crate::icons;
use chrono::{DateTime, Local};
use crumble_calendar::events::{joinable, when_text};
use crumble_calendar::links::{one_paragraph, parse_links};
use crumble_eventkit::{Event, Join, Participant, Response};
use crumble_theme::Surfaces;
use rune::{Color, El, Icon, Tx, col, icon, row, text};
use rune_kit::{Button, ButtonVariant, Kit};

/// Width of the card's content, before the card's own padding.
pub(crate) const CARD_WIDTH: f32 = 320.0;
/// Title lines the card shows before an ellipsis.
const CARD_TITLE_LINES: usize = 2;
/// Description lines the card shows before an ellipsis.
const CARD_DESCRIPTION_LINES: usize = 3;
/// Participants the card lists before "+N more".
const CARD_PARTICIPANTS: usize = 3;
const STATUS_ICON_SIZE: f32 = 14.0;

fn title(event: &Event) -> String {
    if event.title.is_empty() {
        "(No title)".into()
    } else {
        event.title.clone()
    }
}

/// The Event's meeting link, while it can be joined at `now`.
fn join_at(event: &Event, now: DateTime<Local>) -> Option<&Join> {
    event.join.as_ref().filter(|_| joinable(event, now))
}

/// A button that opens the meeting, named after its service.
fn join_button(key: &'static str, join: &Join, k: &Kit) -> El {
    let url = join.url.clone();
    Button::new(format!("Join {}", join.service))
        .variant(ButtonVariant::Contrast)
        .leading(icon(&icons::VIDEO, 16.0))
        .on_press(move |_: &mut Crumble, tx: &mut Tx| {
            // Rune logs a link the system cannot open.
            let _ = tx.open_url(&url);
        })
        .build(k)
        .key(key)
}

/// The icon, color and name of a participant's answer.
fn answer(response: Response, k: &Kit) -> (&'static Icon, Color, &'static str) {
    match response {
        Response::Accepted => (&icons::ACCEPTED, k.c.success.icon, "Accepted"),
        Response::Tentative => (&icons::MAYBE, k.c.warning.icon, "Maybe"),
        Response::Declined => (&icons::DECLINED, k.c.danger.icon, "Declined"),
        Response::Delegated => (&icons::DELEGATED, k.c.icon_muted, "Delegated"),
        Response::Pending => (&icons::AWAITING, k.c.icon_muted, "Awaiting response"),
    }
}

/// A participant's name after an icon for their answer, then whether they organize or are the
/// user. Hovering the row names the answer.
fn participant_row(ix: usize, participant: &Participant, ui: &Surfaces, k: &Kit) -> El {
    let (glyph, color, name) = answer(participant.response, k);
    let role = match (participant.organizer, participant.you) {
        (true, true) => Some("Organizer · You"),
        (true, false) => Some("Organizer"),
        (false, true) => Some("You"),
        (false, false) => None,
    };
    let mut who = text(participant.name.clone())
        .font(k.ty.text_small)
        .color(ui.ink)
        .truncate()
        .min_w(0.0);
    if participant.response == Response::Declined {
        who = who.strike(0, participant.name.len(), None);
    }
    row()
        .key(format!("participant-{ix}"))
        .label(format!("{}, {name}", participant.name))
        .help(name)
        .center_y()
        .gap(8.0)
        .min_w(0.0)
        .child(icon(glyph, STATUS_ICON_SIZE).color(color).shrink_by(0.0))
        .child(who)
        .children(role.map(|role| {
            text(role)
                .font(k.ty.text_small)
                .color(ui.muted)
                .shrink_by(0.0)
        }))
}

/// A small muted heading over a group of details.
fn heading(label: String, ui: &Surfaces, k: &Kit) -> El {
    text(label).font(k.ty.text_xsmall_medium).color(ui.muted)
}

fn participants_heading(count: usize, ui: &Surfaces, k: &Kit) -> El {
    heading(
        match count {
            1 => "1 participant".to_owned(),
            count => format!("{count} participants"),
        },
        ui,
        k,
    )
}

/// The hover card's content: title, when, the start of the description, the first participants,
/// and a Join button while it can be joined at `now`.
pub(crate) fn card(event: &Event, now: DateTime<Local>, ui: &Surfaces, k: &Kit) -> El {
    let more = event.participants.len().saturating_sub(CARD_PARTICIPANTS);
    col()
        .key("event-card-content")
        .w(CARD_WIDTH)
        .gap(12.0)
        .child(
            col()
                .gap(2.0)
                .child(
                    text(title(event))
                        .key("event-card-title")
                        .font(k.ty.body_medium)
                        .color(ui.ink)
                        .wrap()
                        .max_lines(CARD_TITLE_LINES),
                )
                .child(
                    text(when_text(&event.when))
                        .key("event-card-when")
                        .font(k.ty.text_small)
                        .color(ui.muted),
                ),
        )
        .children(event.description.as_deref().map(|description| {
            text(one_paragraph(&parse_links(description).0))
                .key("event-card-description")
                .font(k.ty.text_small)
                .color(ui.muted)
                .wrap()
                .max_lines(CARD_DESCRIPTION_LINES)
        }))
        .children((!event.participants.is_empty()).then(|| {
            col()
                .key("event-card-participants")
                .gap(4.0)
                .child(participants_heading(event.participants.len(), ui, k))
                .children(
                    event
                        .participants
                        .iter()
                        .take(CARD_PARTICIPANTS)
                        .enumerate()
                        .map(|(ix, participant)| participant_row(ix, participant, ui, k)),
                )
                .children((more > 0).then(|| {
                    text(format!("+{more} more"))
                        .key("event-card-more")
                        .font(k.ty.text_small)
                        .color(ui.muted)
                }))
        }))
        .children(join_at(event, now).map(|join| join_button("event-card-join", join, k).w_full()))
}
