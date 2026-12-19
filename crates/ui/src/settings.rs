//! The Settings page: a sidebar of sections on the shared width, and the picked section beside it.

mod calendars;
pub(crate) mod form;
mod general;
mod models;
mod page;
mod recording;
mod section;

use crate::crumble::Crumble;
use crate::route::Route;
use crumble_notify::Status;
use crumble_remote::Job;
use crumble_store::account_label;
use rune::TextEdit;
use rune::Waker;
use rune_kit::SelectState;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub(crate) use models::{LanguageRow, ModelSettings};
pub(crate) use page::view;
pub(crate) use section::SettingsSection;

/// What Settings shows and edits: the picked section and the fields its controls own.
#[derive(Default)]
pub(crate) struct SettingsPage {
    /// The section beside the sidebar. Kept while Crumble runs.
    pub(crate) section: SettingsSection,
    /// The First day of week select's open state.
    pub(crate) first_day: SelectState,
    /// What the AI sections pick from.
    pub(crate) models: models::ModelSettings,
    /// The section Settings last showed, `None` while another page shows, so showing one again
    /// is noticed.
    shown: Option<SettingsSection>,
    /// Each Account's Alias field, by Account id, made when the Account is first listed.
    aliases: HashMap<String, TextEdit>,
    /// What macOS says about notifications, once read. `None` until the first answer.
    pub(crate) notifications: Option<Status>,
    /// Where the answer of a read lands, from the thread macOS answers on, until `poll`.
    inbox: Arc<Mutex<Option<Status>>>,
    /// Wakes the window when an answer lands. `None` until [`Crumble::attach_live`].
    waker: Option<Waker>,
}

impl SettingsPage {
    /// Lets the window wake when macOS answers a read of the notification permission.
    pub(crate) fn attach(&mut self, waker: Waker) {
        self.waker = Some(waker);
    }

    /// Takes the answer of a read that landed. True when it changed what shows.
    pub(crate) fn poll(&mut self) -> bool {
        let landed = self.inbox.lock().ok().and_then(|mut inbox| inbox.take());
        match landed {
            Some(status) if self.notifications != Some(status) => {
                self.notifications = Some(status);
                true
            }
            _ => false,
        }
    }

    /// The Alias field of `account`, made empty when new.
    pub(crate) fn alias_edit(&mut self, account: &str) -> &mut TextEdit {
        self.aliases.entry(account.to_owned()).or_default()
    }

    /// The Alias field of `account` for a view, which cannot make one.
    pub(crate) fn alias_field(&self, account: &str) -> Option<&TextEdit> {
        self.aliases.get(account)
    }
}

impl Crumble {
    /// Reads what macOS says about Crumble's notifications. Does nothing before
    /// [`Crumble::attach_live`], so headless runs never ask the Mac.
    pub(crate) fn refresh_notifications(&self) {
        let Some(waker) = self.settings.waker.clone() else {
            return;
        };
        let inbox = Arc::clone(&self.settings.inbox);
        crumble_notify::authorization(move |status| {
            if let Ok(mut inbox) = inbox.lock() {
                *inbox = Some(status);
            }
            waker();
        });
    }

    /// Enables or Disables an Account, which changes which Events the Calendar page reads.
    pub(crate) fn toggle_account_enabled(&mut self, id: &str) {
        self.store.toggle_account_disabled(id);
        self.refresh_events(false);
    }

    /// Enables or Disables a Calendar.
    pub(crate) fn toggle_calendar_enabled(&mut self, id: &str) {
        self.store.toggle_calendar_disabled(id);
        self.refresh_events(false);
    }

    /// Shows `section` beside the sidebar. Not recorded for Back.
    pub(crate) fn pick_settings_section(&mut self, section: SettingsSection) {
        self.settings.section = section;
        self.settings.shown = Some(section);
        self.section_shown(section);
    }

    /// Follows Settings showing `section`, whether by the sidebar, a link, the rail, Back or
    /// Forward: the models folder is read again, so a Local Model deleted in Finder drops out of
    /// the lists, and Local Models reads SpeechAnalyzer's languages the first time; the listings
    /// that failed are forgotten, and the Models of each Provider the section picked are listed,
    /// once a run.
    fn section_shown(&mut self, section: SettingsSection) {
        if section == SettingsSection::LocalModels {
            self.local_models.shown();
        } else {
            self.local_models.reread();
        }
        self.forget_listing_failures();
        match section {
            SettingsSection::Transcription => self.list_picked_models(&[Job::Transcription]),
            SettingsSection::Summary => self.list_picked_models(&[Job::Summary]),
            SettingsSection::Intelligence => self.list_picked_models(&[Job::Intelligence]),
            _ => {}
        }
    }

    /// Notices Settings being shown or left. True when something drawn changed.
    pub(crate) fn poll_settings_shown(&mut self) -> bool {
        let showing = self.shell.route == Route::Settings;
        match (showing, self.settings.shown) {
            (true, None) => {
                let section = self.settings.section;
                self.settings.shown = Some(section);
                self.section_shown(section);
                true
            }
            (false, Some(_)) => {
                self.settings.shown = None;
                // The dialog belongs to Settings. A key still in its pause is pinged now, and one
                // being pinged keeps its check, so either is kept once it passes.
                self.check_key_if_waiting_for_pause();
                self.providers.dialog.take().is_some()
            }
            _ => false,
        }
    }

    /// Makes an Alias field for each Account that has none, holding its saved Alias, so a view
    /// finds one without making it. True when one was made.
    pub(crate) fn sync_alias_fields(&mut self) -> bool {
        let mut made = false;
        for account in self.calendars.accounts() {
            if self.settings.aliases.contains_key(&account.id) {
                continue;
            }
            let alias = self.store.account_alias(&account.id).unwrap_or_default();
            self.settings
                .aliases
                .insert(account.id.clone(), TextEdit::new(alias));
            made = true;
        }
        made
    }

    /// Saves the Alias typed in `account`'s field, as each keystroke does.
    pub(crate) fn save_alias(&mut self, account: &str) {
        let Some(own) = self
            .calendars
            .accounts()
            .iter()
            .find(|a| a.id == account)
            .map(|a| account_label(a).to_owned())
        else {
            return;
        };
        let alias = self.settings.alias_edit(account).text.clone();
        self.store.set_account_alias(account, &alias, &own);
    }
}
