//! The search field and the filters over the list: streaming, language and sort. Changing any of
//! them shows the section from its top.

use super::LocalModels;
use super::languages;
use super::rows::Sort;
use crate::crumble::Crumble;
use crate::icons;
use crumble_theme::Surfaces;
use rune::{El, Tx, row};
use rune_kit::{
    Combobox, ControlSize, IconButton, IconButtonVariant, Kit, Select, SelectAppearance,
    SelectOption, TextInput,
};

/// The key of the scroll viewport holding the section, which a filter change scrolls to its top.
const SCROLL: &str = "settings-scroll";
/// Width of the language combo box.
const LANGUAGE_WIDTH: f32 = 176.0;
/// Width of the sort select.
const SORT_WIDTH: f32 = 176.0;

impl LocalModels {
    /// Switches to `sort`: picking the order already picked flips its direction.
    pub(super) fn pick_sort(&mut self, sort: Sort) {
        let (last, descending) = self.sorted;
        let descending = if sort == last {
            !descending
        } else {
            sort.descending()
        };
        self.sorted = (sort, descending);
    }
}

/// Shows the section from its top, as the list under a changed filter starts again.
pub(super) fn to_top(tx: &mut Tx) {
    tx.scroll_to_y(SCROLL, 0.0);
}

/// The search field, the streaming toggle, the language combo box and the sort select. Their
/// popups go on `layer`.
pub(super) fn view(s: &Crumble, k: &Kit, _ui: &Surfaces, layer: &mut Vec<El>) -> El {
    let models = &s.local_models;
    let search = TextInput::new(&models.search)
        .placeholder("Search Models by name…")
        .label("Search Models")
        .leading_icon(&icons::SEARCH)
        .clear_button()
        .clear_button_label("Clear search")
        .on_edit(|s: &mut Crumble| &mut s.local_models.search)
        .on_change(|_: &mut Crumble, tx: &mut Tx| to_top(tx))
        .build(k)
        .key("local-models-search")
        .grow(1.0)
        .shrink();

    let streaming = IconButton::new(&icons::AUDIO_WAVE)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Large)
        .pressed(models.streaming)
        .label("Only Models that can stream")
        .help("Only Models that can stream")
        .on_press(|s: &mut Crumble, tx: &mut Tx| {
            s.local_models.streaming = !s.local_models.streaming;
            to_top(tx);
        })
        .build(k)
        .key("local-models-streaming");

    let name = languages::name_of(models.language.as_deref());
    let trigger = Select::new::<&str>("local-models-language-value", &[])
        .current_label(Some(name))
        .label("Language")
        .icon(&icons::GLOBE)
        .appearance(SelectAppearance::Field)
        .width(LANGUAGE_WIDTH)
        .trigger(k);
    let language = Combobox::new(
        "local-models-language",
        &models.language_box,
        languages::options(),
        |s: &mut Crumble| &mut s.local_models.language_box,
    )
    .label("Language")
    .search_placeholder("Search languages…")
    .current(Some(languages::id_of(models.language.as_deref())))
    .trigger(trigger)
    .on_choose(|s: &mut Crumble, id: &str, tx: &mut Tx| {
        s.local_models.language = languages::code_of(id);
        to_top(tx);
    })
    .build(k, layer);

    let (sort, descending) = models.sorted;
    let sorts = Sort::ALL.map(|sort| SelectOption::new(sort.title(), sort.title()));
    let sort_select = Select::options("local-models-sort", sorts)
        .current(Some(sort.title()))
        .label("Sort")
        .icon(if descending {
            &icons::SORT_DESCENDING
        } else {
            &icons::SORT_ASCENDING
        })
        .appearance(SelectAppearance::Field)
        .width(SORT_WIDTH)
        .open_state(&models.sort_select, |s: &mut Crumble| {
            &mut s.local_models.sort_select
        })
        .on_choose(|s: &mut Crumble, id: &str, tx: &mut Tx| {
            if let Some(sort) = Sort::ALL.into_iter().find(|sort| sort.title() == id) {
                s.local_models.pick_sort(sort);
                to_top(tx);
            }
        })
        .build(k, layer);

    row()
        .key("local-models-filters")
        .w_full()
        .gap(8.0)
        .center_y()
        .child(search)
        .child(streaming)
        .child(language)
        .child(sort_select)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picking_the_same_order_again_flips_it_and_another_starts_from_its_own_end() {
        let mut models = LocalModels::default();
        assert_eq!(models.sorted, (Sort::Recommended, true));
        models.pick_sort(Sort::Recommended);
        assert_eq!(models.sorted, (Sort::Recommended, false));
        models.pick_sort(Sort::Size);
        assert_eq!(
            models.sorted,
            (Sort::Size, false),
            "Size runs smallest first"
        );
        models.pick_sort(Sort::Size);
        assert_eq!(models.sorted, (Sort::Size, true));
        models.pick_sort(Sort::Speed);
        assert_eq!(models.sorted, (Sort::Speed, true));
    }
}
