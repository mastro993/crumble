//! The Settings page: a sidebar of sections on the shared width, and the picked section beside it.

mod calendars;
mod form;
mod general;
mod page;
mod recording;
mod section;

use crate::crumble::Crumble;
use crumble_notify::Status;
use rune::TextEdit;
use rune_kit::SelectState;
use std::collections::HashMap;

pub(crate) use page::view;
pub(crate) use section::SettingsSection;

/// What Settings shows and edits: the picked section and the fields its controls own.
#[derive(Default)]
pub(crate) struct SettingsPage {
    /// The section beside the sidebar. Kept while Crumble runs.
    pub(crate) section: SettingsSection,
    /// The First day of week select's open state.
    pub(crate) first_day: SelectState,
    /// Each Account's Alias field, by Account id, made when the Account is first listed.
    aliases: HashMap<String, TextEdit>,
    /// What macOS says about notifications, once read. `None` until the first answer.
    pub(crate) notifications: Option<Status>,
}

impl SettingsPage {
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
    /// Shows `section` beside the sidebar. Not recorded for Back.
    pub(crate) fn pick_settings_section(&mut self, section: SettingsSection) {
        self.settings.section = section;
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
            .map(|a| a.name.clone())
        else {
            return;
        };
        let alias = self.settings.alias_edit(account).text.clone();
        self.store.set_account_alias(account, &alias, &own);
    }
}
