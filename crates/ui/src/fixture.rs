//! Fixture state for headless runs and tests: an in-memory `Store` and made-up Events, so a
//! snapshot never reads the Mac's Calendars or the user's database and asks for no permission.

use crate::crumble::Crumble;
use crate::local_models::LocalModels;
use crate::providers::Providers;
use crate::settings::{LanguageRow, ModelSettings};
use chrono::Utc;
use chrono::{DateTime, Duration, Local, NaiveDate, NaiveTime, TimeZone};
use crumble_calendar::agenda::Span;
use crumble_eventkit::{
    Access, Account, Calendar, Event, Join, Participant, Provider, Response, When,
};
use crumble_local_models::{Downloaded, Library, Model, catalog, find};
use crumble_notes::Notes;
use crumble_notify::Status;
use crumble_remote::Provider as Remote;
use crumble_store::{AccountColor, ProviderSettings, Store};
use crumble_summarize::Availability;
use crumble_sync::{AgendaEvents, CalendarEvents, CalendarSync};
use std::path::PathBuf;

/// A window with made-up Calendars and a week of Events around `now`, on the Home page, with no
/// EventKit reader.
pub fn state(now: DateTime<Local>) -> Crumble {
    let accounts = vec![
        account("work", "Work", Provider::Google),
        account("home", "Home", Provider::Apple),
    ];
    let calendars = vec![
        calendar("work-cal", "work", "Work", 0x4285f4),
        calendar("home-cal", "home", "Home", 0x34a853),
    ];
    let today = now.date_naive();
    let mut crumble = Crumble::new(
        Store::in_memory(),
        notes(now),
        CalendarSync::fixture(Access::Granted, accounts, calendars),
    );
    // A saved Alias and Color, so Settings and the popover show both.
    crumble.store.set_account_alias("work", "Day job", "Work");
    crumble
        .store
        .set_account_color("home", AccountColor::PALETTE[2]);
    crumble.sync_alias_fields();
    crumble.settings.notifications = Some(Status::Allowed);
    ai(&mut crumble);
    crumble.calendar.focused = today;
    crumble.calendar.events = CalendarEvents::fixture(events(today));
    // The Agenda has read the 30 days either side of today, as its first read does.
    let span = Span {
        from: today - Duration::days(30),
        to: today + Duration::days(31),
        calendar_ids: vec!["work-cal".into(), "home-cal".into()],
    };
    crumble.agenda.events = AgendaEvents::fixture(events(today), span);
    crumble
}

/// The AI sections' state: Apple's Model able to run with three locales, the Local Models of
/// [`local_models`], two companies with a key, and a server on this Mac. Summaries stay with
/// Apple's Model, so the Notes pages offer it; the `settings-summary` scene picks a company. No
/// key is real: the Keychain here is in memory.
fn ai(crumble: &mut Crumble) {
    let language = |locale: &str, name: &str| LanguageRow {
        locale: Some(locale.to_owned()),
        name: name.to_owned(),
    };
    let system = LanguageRow {
        locale: None,
        name: "System (English)".to_owned(),
    };
    let languages = vec![
        system,
        language("en_US", "English"),
        language("it_IT", "Italian"),
    ];
    crumble.settings.models = ModelSettings::fixture(Availability::Available, languages);
    crumble.providers = Providers::fixture(&[Remote::Anthropic, Remote::OpenAi]);
    crumble.local_models = local_models();
    let server = ProviderSettings {
        base_url: Some("http://localhost:11434/v1".to_owned()),
        summary_model: Some("llama3.2".to_owned()),
        ..ProviderSettings::default()
    };
    crumble
        .store
        .set_provider(Remote::OpenAiCompatible.id(), server);
}

/// Two downloaded Models and one a sync dropped from Handy's list, no models folder, and the
/// locales SpeechAnalyzer would list.
fn local_models() -> LocalModels {
    let mut downloaded: Vec<Downloaded> = ["whisper-medium", "canary-180m-flash"]
        .into_iter()
        .filter_map(find)
        .map(|model| Downloaded {
            model: model.clone(),
            offered: true,
        })
        .collect();
    if let Some(model) = find("moonshine-tiny") {
        downloaded.push(Downloaded {
            model: Model {
                slug: "retired-model".to_owned(),
                name: "Retired Model".to_owned(),
                ..model.clone()
            },
            offered: false,
        });
    }
    let mut models = LocalModels::with(None, catalog().to_vec(), downloaded);
    let locales = ["en_US", "it_IT", "fr_FR", "de_DE", "es_ES"].map(str::to_owned);
    models.set_apple_languages(&locales);
    models
}

/// Points Local Models at the models folder `dir`, offering `models` in place of Handy's list,
/// and reads what is in it. For tests, which download made-up Models into a folder of their own.
pub fn local_models_in(state: &mut Crumble, dir: PathBuf, models: Vec<Model>) {
    let library = Library::at(dir);
    let downloaded = library.downloaded();
    let mut local = LocalModels::with(Some(library), models, downloaded);
    local.set_apple_languages(&["en_US".to_owned()]);
    state.local_models = local;
}

/// A Note for the Standup and Quick notes from yesterday and the morning, all made up.
fn notes(now: DateTime<Local>) -> Notes {
    let mut notes = Notes::in_memory();
    let today = now.date_naive();
    let made = |notes: &mut Notes,
                event: Option<&Event>,
                at: DateTime<Local>,
                title: Option<&str>,
                memo: &str| {
        let at = at.with_timezone(&Utc);
        let result = notes.create(event, at).and_then(|note| {
            notes.set_title(&note.id, title, at)?;
            notes.set_memo(&note.id, memo, at)
        });
        if let Err(error) = result {
            panic!("fixture Note: {error}");
        }
    };
    let standup = events(today)
        .into_iter()
        .find(|event| event.id == "standup");
    made(
        &mut notes,
        standup.as_ref(),
        at(today, 9, 30),
        Some("Standup notes"),
        "Ship the calendar redesign this week.\nAsk Sam about the offsite budget.",
    );
    made(
        &mut notes,
        None,
        at(today - Duration::days(1), 16, 20),
        Some("Groceries"),
        "Oat milk, coffee, lemons.",
    );
    made(&mut notes, None, at(today, 8, 40), None, "");
    notes
}

fn account(id: &str, name: &str, provider: Provider) -> Account {
    Account {
        id: id.into(),
        name: name.into(),
        email: None,
        provider,
    }
}

fn calendar(id: &str, account_id: &str, name: &str, color: u32) -> Calendar {
    Calendar {
        id: id.into(),
        account_id: account_id.into(),
        name: name.into(),
        color,
    }
}

fn at(date: NaiveDate, hour: u32, minute: u32) -> DateTime<Local> {
    let time = NaiveTime::from_hms_opt(hour, minute, 0).unwrap_or_default();
    // A time skipped by a clock change falls back to the hour after.
    Local
        .from_local_datetime(&date.and_time(time))
        .earliest()
        .unwrap_or_else(|| Local.from_utc_datetime(&date.and_time(time)))
}

fn event(id: &str, calendar_id: &str, title: &str, when: When) -> Event {
    Event {
        id: id.into(),
        series_uid: None,
        occurrence: None,
        calendar_id: calendar_id.into(),
        title: title.into(),
        when,
        location: None,
        description: None,
        join: None,
        participants: Vec::new(),
    }
}

/// A Google Meet link, which Join shows only for an Event happening today that has not ended.
fn meet(room: &str) -> Join {
    Join {
        url: format!("https://meet.example.com/{room}"),
        service: "Google Meet",
    }
}

fn participant(name: &str, response: Response, organizer: bool, you: bool) -> Participant {
    Participant {
        name: name.into(),
        response,
        organizer,
        you,
    }
}

fn timed(date: NaiveDate, from: (u32, u32), to: (u32, u32)) -> When {
    When::Timed {
        start: at(date, from.0, from.1),
        end: at(date, to.0, to.1),
    }
}

/// Events in the days around `today`: two that overlap, one with a description, participants and
/// a meeting link, a short one, one across midnight, an all-day one, and a day with more Events
/// than Month view lists.
fn events(today: NaiveDate) -> Vec<Event> {
    let day = |offset: i64| today + Duration::days(offset);
    vec![
        Event {
            join: Some(meet("standup")),
            ..event(
                "standup",
                "work-cal",
                "Standup",
                timed(today, (9, 30), (10, 0)),
            )
        },
        Event {
            description: Some(
                "Walk through the new onboarding screens.\n\nBring questions on the empty \
                 states, the permission prompts and the copy, and read the notes at \
                 https://example.com/review before we start."
                    .into(),
            ),
            join: Some(meet("design-review")),
            participants: vec![
                participant("Ada Lovelace", Response::Accepted, true, false),
                participant("Margaret Hamilton", Response::Accepted, false, true),
                participant("Grace Hopper", Response::Declined, false, false),
                participant("Alan Turing", Response::Tentative, false, false),
                participant("Edsger Dijkstra", Response::Pending, false, false),
            ],
            ..event(
                "review",
                "work-cal",
                "Design review",
                timed(today, (10, 0), (11, 30)),
            )
        },
        event(
            "coffee",
            "home-cal",
            "Coffee with Sam",
            timed(today, (10, 30), (11, 0)),
        ),
        event(
            "lunch",
            "home-cal",
            "Lunch",
            timed(today, (12, 30), (13, 30)),
        ),
        event(
            "quick",
            "work-cal",
            "Quick sync",
            timed(today, (15, 0), (15, 15)),
        ),
        Event {
            join: Some(meet("planning")),
            ..event(
                "planning",
                "work-cal",
                "Planning",
                timed(day(1), (14, 0), (16, 0)),
            )
        },
        event(
            "late",
            "home-cal",
            "Movie night",
            When::Timed {
                start: at(day(-1), 22, 0),
                end: at(today, 1, 0),
            },
        ),
        event(
            "busy-1",
            "home-cal",
            "Breakfast",
            timed(day(3), (8, 0), (9, 0)),
        ),
        event(
            "busy-2",
            "work-cal",
            "Workshop",
            timed(day(3), (10, 0), (12, 0)),
        ),
        event("busy-3", "home-cal", "Gym", timed(day(3), (13, 0), (14, 0))),
        event(
            "busy-4",
            "work-cal",
            "Retro",
            timed(day(3), (15, 0), (16, 0)),
        ),
        event(
            "busy-5",
            "home-cal",
            "Dinner",
            timed(day(3), (19, 0), (21, 0)),
        ),
        event(
            "offsite",
            "work-cal",
            "Offsite",
            When::AllDay {
                first: day(2),
                last: day(2),
            },
        ),
    ]
}
