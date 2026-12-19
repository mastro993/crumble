//! An Event's details: the buttons the Agenda page's header shows for the selected Event, and
//! the pieces its description and participants boxes share with the Calendar's hover card. All
//! read-only, as Crumble never changes Events; a meeting link becomes a Join button while the
//! Event is today and not over.

use crate::crumble::Crumble;
use crate::icons;
use chrono::{DateTime, Local};
use crumble_calendar::events::joinable;
use crumble_calendar::links::parse_links;
use crumble_eventkit::{Event, Join, Participant, Response};
use crumble_theme::{Surfaces, kit};
use rune::{El, Link, Span, Tx, col, icon, row, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Placement, Popover,
};

/// Width of the description and participants boxes below the header.
const BOX_WIDTH: f32 = 360.0;
/// Space between a header button and the box it opens.
const BOX_GAP: f32 = 16.0;
/// The boxes scroll past this height.
const BOX_MAX_HEIGHT: f32 = 420.0;
/// Space inside a box.
const BOX_PADDING: f32 = 12.0;
const STATUS_ICON_SIZE: f32 = 14.0;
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
pub(crate) fn join_at(event: &Event, now: DateTime<Local>) -> Option<&Join> {
    event.join.as_ref().filter(|_| joinable(event, now))
}

/// A button that opens the meeting, named after its service.
pub(crate) fn join_button(key: &'static str, join: &Join, ui: &Surfaces) -> El {
    let url = join.url.clone();
    Button::new(format!("Join {}", join.service))
        .variant(ButtonVariant::Submit)
        .control_size(ControlSize::Small)
        .leading(icon(&icons::VIDEO, 14.0))
        .on_press(move |_: &mut Crumble, tx: &mut Tx| {
            if let Err(error) = tx.open_url(&url) {
                eprintln!("Could not open the meeting link: {error}");
            }
        })
        .build(kit(ui.dark))
        .key(key)
}

/// A participant's name after an icon for their answer, then whether they organize or are the
/// user. Hovering the row names the answer.
pub(crate) fn participant_row(index: usize, participant: &Participant, ui: &Surfaces) -> El {
    let k = kit(ui.dark);
    let (glyph, color, answer) = match participant.response {
        Response::Accepted => (&icons::CHECK, k.c.success.icon, "Accepted"),
        Response::Tentative => (&icons::HELP_CIRCLE, k.c.warning.icon, "Maybe"),
        Response::Declined => (&icons::CLOSE, k.c.danger.icon, "Declined"),
        Response::Delegated => (&icons::FORWARD, ui.muted, "Delegated"),
        Response::Pending => (&icons::CLOCK, ui.muted, "Awaiting response"),
    };
    let role = match (participant.organizer, participant.you) {
        (true, true) => Some("Organizer · You"),
        (true, false) => Some("Organizer"),
        (false, true) => Some("You"),
        (false, false) => None,
    };
    let name = text(participant.name.clone())
        .font(k.ty.body)
        .color(ui.ink)
        .truncate();
    let name = if participant.response == Response::Declined {
        name.strikes([(0, participant.name.len(), None)])
    } else {
        name
    };
    row()
        .key(format!("participant-{index}"))
        .gap(8.0)
        .center_y()
        .min_w(0.0)
        .label(format!("{}, {answer}", participant.name))
        .help(answer)
        .child(icon(glyph, STATUS_ICON_SIZE).color(color))
        .child(name)
        .children(role.map(|role| text(role).font(k.ty.body).color(ui.muted).shrink_by(0.0)))
}

/// A small muted heading over a group of details, as the sidebar titles its sections.
pub(crate) fn heading(label: String, ui: &Surfaces) -> El {
    text(label)
        .font(kit(ui.dark).ty.text_xsmall_medium)
        .color(ui.muted)
}

/// "1 participant" or "N participants".
pub(crate) fn participants_heading(count: usize, ui: &Surfaces) -> El {
    heading(
        match count {
            1 => "1 participant".to_owned(),
            count => format!("{count} participants"),
        },
        ui,
    )
}

/// `body` with its links underlined in the link color, each opening in the browser when
/// pressed, Tab reaching each one.
pub(crate) fn linked_text(key: &'static str, body: &str, ui: &Surfaces) -> El {
    let k = kit(ui.dark);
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
    let k = kit(ui.dark);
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
            .child(heading("Description".to_owned(), ui))
            .child(linked_text("event-description-text", description, ui));
        buttons = buttons.child(boxed(
            DESCRIPTION_KEY,
            trigger,
            content,
            open == Some(Details::Description),
            ui,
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
            .child(participants_heading(count, ui))
            .children(
                event
                    .participants
                    .iter()
                    .enumerate()
                    .map(|(index, participant)| participant_row(index, participant, ui)),
            );
        buttons = buttons.child(boxed(
            PARTICIPANTS_KEY,
            trigger,
            content,
            open == Some(Details::Participants),
            ui,
            layer,
        ));
    }
    buttons.children(join_at(event, now).map(|join| join_button(JOIN_KEY, join, ui)))
}

/// `trigger` with `content` in a box below it while `open`.
fn boxed(
    key: &'static str,
    trigger: El,
    content: El,
    open: bool,
    ui: &Surfaces,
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
        .build(kit(ui.dark), layer)
}

impl Crumble {
    /// Opens the box `details` names, or closes it when it is the one open.
    pub(crate) fn toggle_details(&mut self, details: Details) {
        self.agenda.details = (self.agenda.details != Some(details)).then_some(details);
    }
}
