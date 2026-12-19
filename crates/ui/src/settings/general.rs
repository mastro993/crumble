//! General: the First day of week select.

use super::form::{FIELD_WIDTH, card, setting_row};
use crate::crumble::Crumble;
use chrono::Weekday;
use crumble_theme::Surfaces;
use rune::El;
use rune_kit::{Kit, Select, SelectAppearance, SelectOption};

/// The days a week can start on, with the ids the select keeps.
const DAYS: [(Weekday, &str, &str); 3] = [
    (Weekday::Mon, "mon", "Monday"),
    (Weekday::Sun, "sun", "Sunday"),
    (Weekday::Sat, "sat", "Saturday"),
];

/// The General section's cards, with the select's menu pushed on `layer`.
pub(super) fn view(s: &Crumble, k: &Kit, ui: &Surfaces, layer: &mut Vec<El>) -> Vec<El> {
    let current = s.store.first_day_of_week();
    let id = DAYS
        .iter()
        .find(|(day, ..)| *day == current)
        .map(|(_, id, _)| *id);
    let options = DAYS.map(|(_, id, name)| SelectOption::new(id, name));
    let select = Select::options("settings-first-day", options)
        .current(id)
        .label("First day of week")
        .appearance(SelectAppearance::Field)
        .width(FIELD_WIDTH)
        .open_state(&s.settings.first_day, |s: &mut Crumble| {
            &mut s.settings.first_day
        })
        .on_choose(|s: &mut Crumble, id: &str, _| {
            if let Some((day, ..)) = DAYS.iter().find(|(_, d, _)| *d == id) {
                s.store.set_first_day_of_week(*day);
            }
        })
        .build(k, layer);
    vec![card(
        ui,
        "settings-general-card",
        vec![setting_row(
            k,
            ui,
            "settings-first-day-row",
            "First day of week",
            select,
        )],
    )]
}
