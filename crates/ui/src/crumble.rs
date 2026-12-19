//! The main window's state, `S` of the Rune app (ADR 0012): one struct, its fields grouped by
//! area, each with one owner.

use crate::agenda::AgendaPage;
use crate::calendar::CalendarPage;
use crate::calendars_popover::CalendarsPopover;
use crate::engines::Engines;
use crate::local_models::LocalModels;
use crate::note::NotePage;
use crate::provider_reads::ProviderReads;
use crate::providers::Providers;
use crate::recording::Recording;
use crate::settings::SettingsPage;
use crate::shell::Shell;
use crate::suggestions::Suggestions;
use crate::summarization::Summarization;
use crate::transcription::Transcription;
use chrono::{DateTime, Local};
use crumble_eventkit::Access;
use crumble_notes::Notes;
use crumble_store::Store;
use crumble_sync::{CalendarSync, Polled};
use crumble_theme::Surfaces;
use rune::{AppHandle, Color, Tx};
use std::sync::Arc;

/// Everything the window shows and changes. Views only read it; handlers and `poll` change it.
pub struct Crumble {
    /// Written through its own methods, on the UI thread.
    pub(crate) store: Store,
    /// Notes and Quick notes, written through its own methods, on the UI thread.
    pub(crate) notes: Notes,
    /// Calendar access, Accounts and Calendars, read from EventKit by `poll`.
    pub(crate) calendars: CalendarSync,
    pub(crate) shell: Shell,
    pub(crate) calendar: CalendarPage,
    pub(crate) agenda: AgendaPage,
    pub(crate) note: NotePage,
    /// The running Recording and the Note it is about.
    pub(crate) recording: Recording,
    /// The notifications that offer to record a starting meeting.
    pub(crate) suggestions: Suggestions,
    /// The Transcript queue and its running job.
    pub(crate) transcription: Transcription,
    /// The Summary queue and its running job.
    pub(crate) summarization: Summarization,
    /// What runs the jobs: the Mac, or in a test a script.
    pub(crate) engines: Engines,
    pub(crate) settings: SettingsPage,
    pub(crate) popover: CalendarsPopover,
    /// Remote Providers' keys and Models, and the dialog that sets one up.
    pub(crate) providers: Providers,
    /// Local Models: Handy's list, the downloaded ones and the downloads running.
    pub(crate) local_models: LocalModels,
    /// What the jobs read of Providers, keys, Apple's Models and the Local Models.
    pub(crate) provider_reads: ProviderReads,
    /// The handle jobs and macOS's answers report through, set by [`Crumble::connect`].
    pub(crate) app: Option<AppHandle<Crumble>>,
    /// Whether [`Crumble::attach_live`] ran.
    attached: bool,
}

impl Crumble {
    /// State around `store`, `notes` and `calendars`, on the Home page.
    pub(crate) fn new(store: Store, notes: Notes, calendars: CalendarSync) -> Self {
        Self {
            calendar: CalendarPage::new(store.calendar_view()),
            store,
            notes,
            calendars,
            shell: Shell::default(),
            agenda: AgendaPage::default(),
            note: NotePage::default(),
            recording: Recording::default(),
            suggestions: Suggestions::default(),
            transcription: Transcription::default(),
            summarization: Summarization::default(),
            engines: Engines::default(),
            settings: SettingsPage::default(),
            popover: CalendarsPopover::default(),
            providers: Providers::fixture(&[]),
            local_models: LocalModels::default(),
            provider_reads: ProviderReads::fixture(&[]),
            app: None,
            attached: false,
        }
    }

    /// The state of the running app: Crumble's database, and sync types with no reader until
    /// [`Crumble::attach_live`] runs in `on_ready`, after the first frame.
    pub fn live() -> Self {
        let mut live = Self::new(Store::open(), Notes::open(), CalendarSync::default());
        live.recording = Recording::live();
        live.suggestions = Suggestions::live();
        live.engines = Engines::Mac;
        live.providers = Providers::live();
        live.local_models = LocalModels::open();
        live.provider_reads = ProviderReads::live();
        live
    }

    /// Lets jobs and macOS's answers report through `app`, as downloads, key checks, listings
    /// and the microphone's answer do. Done by [`Crumble::attach_live`] too; tests and fixtures
    /// call it alone, as it reads nothing from the Mac.
    pub fn connect(&mut self, app: &AppHandle<Crumble>) {
        self.app = Some(app.clone());
    }

    /// Starts reading EventKit: the access, the Accounts and Calendars, and the Calendar page's
    /// Events, each waking the window when a read lands. Does nothing twice.
    pub fn attach_live(&mut self, app: &AppHandle<Crumble>, now: std::time::SystemTime) {
        if self.attached {
            return;
        }
        self.attached = true;
        self.connect(app);
        // Recordings a crash cut short keep what their files hold, before anything records.
        if let Err(error) = self
            .notes
            .recover_recordings(crumble_audio::recorded_length, now.into())
        {
            eprintln!("Could not recover the Recordings left unfinished: {error:#}");
        }
        // What Settings and the jobs read, then the Summaries older Transcripts lack, for a
        // Summary Model that keeps them on this Mac.
        self.read_apple();
        self.provider_reads.read(self.engines.apple_availability());
        self.summarize_unsummarized();
        let handle = app.clone();
        let waker: rune::Waker = Arc::new(move || handle.wake());
        self.calendars.attach(waker.clone());
        self.calendar.events.attach(waker.clone());
        self.agenda.events.attach(waker.clone());
        self.settings.attach(waker.clone());
        self.suggestions.attach(waker);
        self.refresh_events(false);
        self.read_notification_status();
        self.refresh_notifications();
        // The first poll starts the minute check, and reads today's Events.
        app.wake();
    }

    /// Shows or hides the sidebar of the page on screen; only the Agenda page has one.
    pub fn toggle_sidebar(&mut self) {
        self.shell.toggle_sidebar();
    }

    /// Opens the page before this one in the history, if any.
    pub fn go_back(&mut self) {
        self.shell.go_back();
    }

    /// Opens the page after this one in the history, if any.
    pub fn go_forward(&mut self) {
        self.shell.go_forward();
    }

    /// The color of the Account that owns `calendar_id`, in the appearance `ui` is for; `None`
    /// when the Calendar is gone.
    pub(crate) fn calendar_color(&self, calendar_id: &str, ui: &Surfaces) -> Option<Color> {
        let calendar = self
            .calendars
            .calendars()
            .iter()
            .find(|c| c.id == calendar_id)?;
        let (dark, light) = self.store.account_color(&calendar.account_id).tones();
        Some(Color::srgb(if ui.dark { dark } else { light }))
    }

    /// Reads the Events of the dates on screen in the shown Calendars, unless they are already
    /// read; `force` reads again anyway, as after EventKit reports a change. True when the shown
    /// Events changed at once, as when none are wanted any more.
    pub(crate) fn refresh_events(&mut self, force: bool) -> bool {
        let CalendarPage { view, focused, .. } = self.calendar;
        let range = (self.calendars.access() == Access::Granted)
            .then(|| view.event_range(focused, self.store.first_day_of_week()))
            .flatten();
        let ids = self.store.shown_calendar_ids(self.calendars.calendars());
        self.calendar.events.refresh(range, ids, force)
    }

    /// Takes what EventKit reads landed and keeps the Agenda current as of `now`. True when
    /// something drawn changed, so a window at rest draws nothing.
    pub(crate) fn poll(&mut self, now: DateTime<Local>, tx: &mut Tx) -> bool {
        // An EventKit change, or an answer to the access prompt, can move the Events too.
        let polled = self.calendars.poll();
        if polled.eventkit_changed {
            self.agenda.events.mark_stale();
        }
        if polled.changed {
            self.sync_alias_fields();
            self.prune_popover();
        }
        let cleared = reread(polled).is_some_and(|force| self.refresh_events(force));
        let landed = self.calendar.events.poll();
        let agenda = self.poll_agenda(now, tx);
        let note = self.poll_note(tx.clock(), now.with_timezone(&chrono::Utc));
        let recording = self.poll_recording(tx);
        let playing = self.poll_player(tx);
        let toast = self.shell.expire_toast(now.into());
        let suggestions = self.poll_suggestions(now, polled, tx);
        let untranscribed = self.poll_transcription();
        let notified = self.settings.poll();
        let shown = self.poll_settings_shown();
        let apple = self.poll_apple(tx.clock());
        let paused = self.poll_key_pause(tx.clock());
        polled.changed
            || cleared
            || landed
            || agenda
            || note
            || recording
            || playing
            || toast
            || suggestions
            || untranscribed
            || notified
            || shown
            || apple
            || paused
    }
}

/// Whether the Events need a look after `polled`, and whether the read must be forced. New
/// Calendars or access can change which Events are wanted; an EventKit change can move Events
/// whatever is wanted. A read of what is already held is skipped, so unforced is cheap.
fn reread(polled: Polled) -> Option<bool> {
    (polled.changed || polled.eventkit_changed).then_some(polled.eventkit_changed)
}

/// `AppSpec::poll`: [`Crumble::poll`] and the Event card's timers, both every time so neither
/// cuts the other short. True when either changed something drawn.
pub(crate) fn poll(s: &mut Crumble, clock: f64, tx: &mut Tx) -> bool {
    let changed = s.poll(tx.wall_time().into(), tx) | s.poll_card(clock, tx);
    if changed {
        // The rows of the Agenda fade in once the first read lands; everything else is drawn at
        // once.
        if s.agenda.take_first_read() {
            tx.animated();
        } else {
            tx.instant();
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn landed_calendars_ask_for_an_unforced_read_and_an_eventkit_change_for_a_forced_one() {
        let polled = |changed, eventkit_changed| Polled {
            changed,
            eventkit_changed,
        };
        assert_eq!(reread(polled(false, false)), None);
        assert_eq!(reread(polled(true, false)), Some(false));
        assert_eq!(reread(polled(false, true)), Some(true));
        assert_eq!(reread(polled(true, true)), Some(true));
    }
}
