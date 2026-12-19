//! An Event's details, read-only, as Crumble never changes Events: the Calendar page's hover
//! card over an Event chip, and the buttons the Agenda page's header shows for the selected
//! Event with the description and participants boxes they open. Both share the title, the
//! participant rows and the Join button, which a meeting link becomes while the Event is today
//! and not over.

use crate::crumble::Crumble;
use crate::icons;
use chrono::{DateTime, Local};
use crumble_calendar::events::{joinable, when_text};
use crumble_calendar::links::{one_paragraph, parse_links};
use crumble_eventkit::{Event, Join, Participant, Response};
use crumble_theme::Surfaces;
use rune::{Color, El, Icon, Link, Span, TextStyle, Tx, col, icon, row, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Placement, Popover,
};

const STATUS_ICON_SIZE: f32 = 14.0;

/// Width of the card's content, before the card's own padding.
pub(crate) const CARD_WIDTH: f32 = 320.0;
/// Title lines the card shows before an ellipsis.
const CARD_TITLE_LINES: usize = 2;
/// Description lines the card shows before an ellipsis.
const CARD_DESCRIPTION_LINES: usize = 3;
/// Participants the card lists before "+N more".
const CARD_PARTICIPANTS: usize = 3;

/// Width of the description and participants boxes below the header.
const BOX_WIDTH: f32 = 360.0;
/// Space between a header button and the box it opens.
const BOX_GAP: f32 = 16.0;
/// The boxes scroll past this height.
const BOX_MAX_HEIGHT: f32 = 420.0;
/// Space inside a box.
const BOX_PADDING: f32 = 12.0;
/// Keys of the header buttons, which open the boxes of the same name.
pub(crate) const DESCRIPTION_KEY: &str = "event-description";
pub(crate) const PARTICIPANTS_KEY: &str = "event-participants";
pub(crate) const JOIN_KEY: &str = "event-header-join";

/// Which box of the selected Event is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Details {
    Description,
    Participants,
}

/// The Event's title, or `(No title)`.
pub(crate) fn title(event: &Event) -> String {
    if event.title.is_empty() {
        "(No title)".to_owned()
    } else {
        event.title.clone()
    }
}

/// The Event's meeting link, while it can be joined at `now`.
fn join_at(event: &Event, now: DateTime<Local>) -> Option<&Join> {
    event.join.as_ref().filter(|_| joinable(event, now))
}

/// A button that opens the meeting, named after its service, its video icon `icon_size` points
/// wide. The caller picks its variant and size, and builds it.
fn join_button(join: &Join, icon_size: f32) -> Button {
    let url = join.url.clone();
    Button::new(format!("Join {}", join.service))
        .leading(icon(&icons::VIDEO, icon_size))
        .on_press(move |_: &mut Crumble, tx: &mut Tx| {
            if let Err(error) = tx.open_url(&url) {
                eprintln!("Could not open the meeting link: {error}");
            }
        })
}

/// The icon, color and name of a participant's answer.
fn answer(response: Response, k: &Kit) -> (&'static Icon, Color, &'static str) {
    match response {
        Response::Accepted => (&icons::CHECK, k.c.success.icon, "Accepted"),
        Response::Tentative => (&icons::HELP_CIRCLE, k.c.warning.icon, "Maybe"),
        Response::Declined => (&icons::CLOSE, k.c.danger.icon, "Declined"),
        Response::Delegated => (&icons::FORWARD, k.c.icon_muted, "Delegated"),
        Response::Pending => (&icons::CLOCK, k.c.icon_muted, "Awaiting response"),
    }
}

/// A participant's name in `font` after an icon for their answer, then whether they organize or
/// are the user. Hovering the row names the answer.
fn participant_row(
    index: usize,
    participant: &Participant,
    font: TextStyle,
    ui: &Surfaces,
    k: &Kit,
) -> El {
    let (glyph, color, name) = answer(participant.response, k);
    let role = match (participant.organizer, participant.you) {
        (true, true) => Some("Organizer · You"),
        (true, false) => Some("Organizer"),
        (false, true) => Some("You"),
        (false, false) => None,
    };
    let mut who = text(participant.name.clone())
        .font(font)
        .color(ui.ink)
        .truncate()
        .min_w(0.0);
    if participant.response == Response::Declined {
        who = who.strike(0, participant.name.len(), None);
    }
    row()
        .key(format!("participant-{index}"))
        .label(format!("{}, {name}", participant.name))
        .help(name)
        .center_y()
        .gap(8.0)
        .min_w(0.0)
        .child(icon(glyph, STATUS_ICON_SIZE).color(color).shrink_by(0.0))
        .child(who)
        .children(role.map(|role| text(role).font(font).color(ui.muted).shrink_by(0.0)))
}

/// A small muted heading over a group of details, as the sidebar titles its sections.
fn heading(label: String, ui: &Surfaces, k: &Kit) -> El {
    text(label).font(k.ty.text_xsmall_medium).color(ui.muted)
}

/// "1 participant" or "N participants".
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
                        .map(|(ix, participant)| {
                            participant_row(ix, participant, k.ty.text_small, ui, k)
                        }),
                )
                .children((more > 0).then(|| {
                    text(format!("+{more} more"))
                        .key("event-card-more")
                        .font(k.ty.text_small)
                        .color(ui.muted)
                }))
        }))
        .children(join_at(event, now).map(|join| {
            join_button(join, 16.0)
                .variant(ButtonVariant::Contrast)
                .build(k)
                .key("event-card-join")
                .w_full()
        }))
}

/// `body` with its links underlined in the link color, each opening in the browser when
/// pressed, Tab reaching each one.
fn linked_text(key: &'static str, body: &str, ui: &Surfaces, k: &Kit) -> El {
    let color = k.c.info.icon;
    let (flat, links) = parse_links(body);
    let spans: Vec<Span> = links
        .iter()
        .map(|(range, _)| {
            Span::new(range.start, range.end)
                .color(color)
                .underline(color)
        })
        .collect();
    let mut element = text(flat)
        .key(key)
        .font(k.ty.body)
        .color(ui.ink)
        .selectable(true)
        .spans(spans);
    let mut urls = Vec::new();
    for (index, (range, url)) in links.into_iter().enumerate() {
        element = element.link(Link::new(range, index.to_string()).href(url.clone()));
        urls.push(url);
    }
    element.on_link(move |_: &mut Crumble, id: &str, tx: &mut Tx| {
        let url = id.parse::<usize>().ok().and_then(|index| urls.get(index));
        if let Some(Err(error)) = url.map(|url| tx.open_url(url)) {
            eprintln!("Could not open the link: {error}");
        }
    })
}

/// A button for each of the description, the participants, and joining while it can be joined at
/// `now`. The description and participants open in boxes below their button, in the overlay
/// `layer`, which close when clicked away from or with Escape.
pub(crate) fn buttons(
    event: &Event,
    open: Option<Details>,
    now: DateTime<Local>,
    ui: &Surfaces,
    layer: &mut Vec<El>,
) -> El {
    let k = crumble_theme::kit(ui.dark);
    let mut buttons = row()
        .key("event-buttons")
        .shrink_by(0.0)
        .center_y()
        .gap(4.0);
    if let Some(description) = &event.description {
        let trigger = IconButton::new(&icons::DESCRIPTION)
            .variant(IconButtonVariant::GhostMuted)
            .label("Description")
            .help("Description")
            .side(28.0)
            .on_press(|s: &mut Crumble| s.toggle_details(Details::Description))
            .build(k)
            .key(DESCRIPTION_KEY);
        let content = col()
            .gap(8.0)
            .child(heading("Description".to_owned(), ui, k))
            .child(linked_text("event-description-text", description, ui, k));
        buttons = buttons.child(boxed(
            DESCRIPTION_KEY,
            trigger,
            content,
            open == Some(Details::Description),
            k,
            layer,
        ));
    }
    if !event.participants.is_empty() {
        let count = event.participants.len();
        let trigger = Button::new(count.to_string())
            .variant(ButtonVariant::GhostMuted)
            .control_size(ControlSize::Small)
            .leading(icon(&icons::PARTICIPANTS, 16.0))
            .help("Participants")
            .on_press(|s: &mut Crumble| s.toggle_details(Details::Participants))
            .build(k)
            .key(PARTICIPANTS_KEY)
            .label(format!("Participants, {count}"));
        let content = col()
            .gap(8.0)
            .child(participants_heading(count, ui, k))
            .children(
                event
                    .participants
                    .iter()
                    .enumerate()
                    .map(|(index, participant)| {
                        participant_row(index, participant, k.ty.body, ui, k)
                    }),
            );
        buttons = buttons.child(boxed(
            PARTICIPANTS_KEY,
            trigger,
            content,
            open == Some(Details::Participants),
            k,
            layer,
        ));
    }
    buttons.children(join_at(event, now).map(|join| {
        join_button(join, 14.0)
            .variant(ButtonVariant::Submit)
            .control_size(ControlSize::Small)
            .build(k)
            .key(JOIN_KEY)
    }))
}

/// `trigger` with `content` in a box below it while `open`.
fn boxed(
    key: &'static str,
    trigger: El,
    content: El,
    open: bool,
    k: &Kit,
    layer: &mut Vec<El>,
) -> El {
    Popover::new(key)
        .trigger(trigger)
        .placement(Placement::BottomEnd)
        .gutter(BOX_GAP)
        .width(BOX_WIDTH)
        .padding(BOX_PADDING)
        .close_on_escape(true)
        .child(
            col()
                .max_h(BOX_MAX_HEIGHT)
                .scroll(rune::ScrollSpec::default())
                .child(content),
        )
        .open(open)
        .on_close(|s: &mut Crumble| s.agenda.details = None)
        .build(k, layer)
}

impl Crumble {
    /// Opens the box `details` names, or closes it when it is the one open.
    pub(crate) fn toggle_details(&mut self, details: Details) {
        self.agenda.details = (self.agenda.details != Some(details)).then_some(details);
    }
}
