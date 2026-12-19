//! Which rows the Local Models list shows, and in what order: the Models of Handy's list and the
//! downloaded ones under the search, streaming and language filters, each group in the picked
//! order. Pure data, so plain tests cover it.

use crumble_local_models::{Downloaded, Filter, Model};

/// The name Apple's Model is searched by.
pub(super) const APPLE_NAME: &str = "Apple SpeechAnalyzer";

/// What each group's Models are ordered by.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(super) enum Sort {
    /// Handy's recommended Models, in its order, then the rest in the list's.
    Recommended,
    Accuracy,
    Speed,
    Size,
}

impl Sort {
    /// Every order, in the sort select's order.
    pub(super) const ALL: [Sort; 4] = [Sort::Recommended, Sort::Accuracy, Sort::Speed, Sort::Size];

    /// The order's name in the select.
    pub(super) fn title(self) -> &'static str {
        match self {
            Sort::Recommended => "Recommended",
            Sort::Accuracy => "Accuracy",
            Sort::Speed => "Speed",
            Sort::Size => "Size",
        }
    }

    /// Whether this order first runs from the most down: all but Size, which puts the smallest
    /// first.
    pub(super) fn descending(self) -> bool {
        self != Sort::Size
    }

    /// Puts `models` in this order, from the most down when `descending`; Models that tie keep
    /// theirs.
    pub(super) fn apply<T>(self, descending: bool, models: &mut [T], model: impl Fn(&T) -> &Model) {
        let rank = |model: &Model| model.recommended.unwrap_or(u32::MAX);
        models.sort_by(|a, b| {
            let (a, b) = (model(a), model(b));
            let order = match self {
                // A lower rank is more recommended.
                Sort::Recommended => rank(b).cmp(&rank(a)),
                Sort::Accuracy => a.accuracy.cmp(&b.accuracy),
                Sort::Speed => a.speed.cmp(&b.speed),
                Sort::Size => a.file.size.cmp(&b.file.size),
            };
            if descending { order.reverse() } else { order }
        });
    }
}

/// A Model the list shows.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Card {
    /// Downloaded, and whether Handy's list still offers it.
    Downloaded(Box<Model>, bool),
    Available(Box<Model>),
}

impl Card {
    /// The Model's slug.
    pub(super) fn slug(&self) -> &str {
        match self {
            Card::Downloaded(model, _) => &model.slug,
            Card::Available(model) => &model.slug,
        }
    }
}

/// Where a row sits in its group's card: the first draws its top, the last its bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place {
    pub(super) first: bool,
    pub(super) last: bool,
}

/// A row of the list under the filters.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Row {
    /// A group's heading.
    Label(&'static str),
    /// Apple's built-in Model, at the top of the Downloaded card.
    Apple(Place),
    Card(Card, Place),
    /// The line in place of the cards when no Model matches.
    Nothing,
    /// Where the list and its scores come from.
    Credit,
}

/// What narrows and orders the list.
#[derive(Clone, Copy, Debug)]
pub(super) struct View<'a> {
    pub(super) query: &'a str,
    pub(super) streaming: bool,
    /// An ISO 639 code, or `None` for every language.
    pub(super) language: Option<&'a str>,
    pub(super) sort: Sort,
    pub(super) descending: bool,
    /// The ISO 639 code of each locale SpeechAnalyzer transcribes.
    pub(super) apple_languages: &'a [String],
}

/// The rows under `view`: the downloaded Models with Apple's first, then those available.
pub(super) fn rows(view: &View, models: &[Model], downloaded: &[Downloaded]) -> Vec<Row> {
    let filter = Filter {
        query: view.query,
        streaming: view.streaming,
        language: view.language,
    };
    // `None` is Apple's built-in Model.
    let mut mine: Vec<Option<Card>> = apple_matches(view).then_some(None).into_iter().collect();
    let mut matching: Vec<&Downloaded> = (downloaded.iter())
        .filter(|downloaded| downloaded.model.matches(&filter))
        .collect();
    view.sort
        .apply(view.descending, &mut matching, |downloaded| {
            &downloaded.model
        });
    mine.extend(matching.into_iter().map(|downloaded| {
        Some(Card::Downloaded(
            Box::new(downloaded.model.clone()),
            downloaded.offered,
        ))
    }));
    let any_downloaded = !mine.is_empty();
    let mut available: Vec<&Model> = models
        .iter()
        .filter(|model| {
            model.matches(&filter) && !downloaded.iter().any(|d| d.model.slug == model.slug)
        })
        .collect();
    view.sort
        .apply(view.descending, &mut available, |model| model);
    let shown = any_downloaded || !available.is_empty();

    let mut rows = vec![Row::Label("Downloaded")];
    push_group(&mut rows, mine);
    rows.push(Row::Label("Available to download"));
    push_group(
        &mut rows,
        (available.into_iter())
            .map(|model| Some(Card::Available(Box::new(model.clone()))))
            .collect(),
    );
    if !shown {
        rows.push(Row::Nothing);
    }
    rows.push(Row::Credit);
    rows
}

/// Adds `group`'s rows, which share one card, `None` being Apple's built-in Model.
fn push_group(rows: &mut Vec<Row>, group: Vec<Option<Card>>) {
    let last = group.len().saturating_sub(1);
    rows.extend(group.into_iter().enumerate().map(|(ix, card)| {
        let place = Place {
            first: ix == 0,
            last: ix == last,
        };
        match card {
            None => Row::Apple(place),
            Some(card) => Row::Card(card, place),
        }
    }));
}

/// Whether Apple's built-in Model shows under `view`: it does not stream, and it transcribes the
/// languages of SpeechAnalyzer's locales.
fn apple_matches(view: &View) -> bool {
    let name = APPLE_NAME.to_lowercase();
    let query = view.query.trim().to_lowercase();
    query.split_whitespace().all(|word| name.contains(word))
        && !view.streaming
        && view
            .language
            .is_none_or(|language| view.apple_languages.iter().any(|code| code == language))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crumble_local_models::catalog;

    fn view<'a>(apple_languages: &'a [String]) -> View<'a> {
        View {
            query: "",
            streaming: false,
            language: None,
            sort: Sort::Recommended,
            descending: true,
            apple_languages,
        }
    }

    fn downloaded(slug: &str) -> Downloaded {
        let Some(model) = catalog().iter().find(|model| model.slug == slug) else {
            panic!("no Model {slug} in the list");
        };
        Downloaded {
            model: model.clone(),
            offered: true,
        }
    }

    #[test]
    fn a_sort_orders_models_either_way_and_keeps_ties_in_order() {
        let mut models: Vec<&Model> = catalog().iter().collect();
        Sort::Speed.apply(true, &mut models, |model| model);
        assert!(models.windows(2).all(|pair| pair[0].speed >= pair[1].speed));
        Sort::Accuracy.apply(true, &mut models, |model| model);
        assert!(models.windows(2).all(|pair| {
            pair[0].accuracy > pair[1].accuracy
                || (pair[0].accuracy == pair[1].accuracy && pair[0].speed >= pair[1].speed)
        }));
        Sort::Accuracy.apply(false, &mut models, |model| model);
        assert!(models.windows(2).all(|pair| {
            pair[0].accuracy < pair[1].accuracy
                || (pair[0].accuracy == pair[1].accuracy && pair[0].speed >= pair[1].speed)
        }));
        Sort::Size.apply(Sort::Size.descending(), &mut models, |model| model);
        assert!(
            models
                .windows(2)
                .all(|pair| pair[0].file.size <= pair[1].file.size)
        );
        Sort::Recommended.apply(true, &mut models, |model| model);
        assert!(models[0].recommended.is_some());
        Sort::Recommended.apply(false, &mut models, |model| model);
        assert!(
            models
                .last()
                .is_some_and(|model| model.recommended.is_some())
        );
    }

    #[test]
    fn only_size_first_runs_from_the_least() {
        assert!(Sort::ALL.iter().filter(|sort| !sort.descending()).count() == 1);
        assert!(!Sort::Size.descending());
    }

    #[test]
    fn downloaded_models_come_first_with_apples_at_the_top_of_its_card() {
        let have = [
            downloaded("canary-180m-flash"),
            downloaded("whisper-medium"),
        ];
        let rows = rows(&view(&[]), catalog(), &have);
        assert_eq!(rows[0], Row::Label("Downloaded"));
        assert!(matches!(
            rows[1],
            Row::Apple(Place {
                first: true,
                last: false
            })
        ));
        let Row::Card(Card::Downloaded(..), Place { last: true, .. }) = &rows[3] else {
            panic!("the second downloaded Model closes the card: {:?}", rows[3]);
        };
        assert_eq!(rows[4], Row::Label("Available to download"));
        let available: Vec<_> = rows
            .iter()
            .filter_map(|row| match row {
                Row::Card(Card::Available(model), _) => Some(model.slug.as_str()),
                _ => None,
            })
            .collect();
        assert!(!available.contains(&"canary-180m-flash"));
        assert!(!available.contains(&"whisper-medium"));
        assert_eq!(rows.last(), Some(&Row::Credit));
    }

    #[test]
    fn a_group_is_one_card_so_only_its_first_row_has_a_top_and_its_last_a_bottom() {
        let rows = rows(&view(&[]), catalog(), &[]);
        let places: Vec<Place> = rows
            .iter()
            .skip_while(|row| **row != Row::Label("Available to download"))
            .filter_map(|row| match row {
                Row::Card(_, place) => Some(*place),
                _ => None,
            })
            .collect();
        assert!(places.len() > 2);
        assert!(places[0].first && !places[0].last);
        assert!(places.last().is_some_and(|p| p.last && !p.first));
        assert!(
            places[1..places.len() - 1]
                .iter()
                .all(|p| !p.first && !p.last)
        );
    }

    #[test]
    fn the_search_streaming_and_language_filters_narrow_both_groups() {
        let have = [downloaded("canary-180m-flash")];
        let mut v = view(&[]);
        v.query = "no such model";
        let none = rows(&v, catalog(), &have);
        assert_eq!(
            none,
            [
                Row::Label("Downloaded"),
                Row::Label("Available to download"),
                Row::Nothing,
                Row::Credit
            ]
        );
        v.query = "180m";
        assert!(
            rows(&v, catalog(), &have)
                .iter()
                .any(|row| matches!(row, Row::Card(Card::Downloaded(..), _)))
        );
        assert!(!rows(&v, catalog(), &have).contains(&Row::Nothing));
        v.query = "";
        v.streaming = true;
        let streaming = rows(&v, catalog(), &have);
        assert!(
            streaming
                .iter()
                .filter_map(|row| match row {
                    Row::Card(Card::Available(model), _) => Some(model.streaming),
                    _ => None,
                })
                .all(|streams| streams)
        );
        assert!(
            !streaming.iter().any(|row| matches!(row, Row::Apple(_))),
            "Apple's Model does not stream"
        );
    }

    #[test]
    fn apple_shows_for_a_language_its_locales_cover_and_matches_its_name() {
        let locales = vec!["en".to_owned(), "it".to_owned()];
        let mut v = view(&locales);
        v.language = Some("it");
        assert!(
            rows(&v, catalog(), &[])
                .iter()
                .any(|row| matches!(row, Row::Apple(_)))
        );
        v.language = Some("fr");
        assert!(
            !rows(&v, catalog(), &[])
                .iter()
                .any(|row| matches!(row, Row::Apple(_)))
        );
        v.language = None;
        v.query = "speech analyzer";
        assert!(
            rows(&v, catalog(), &[])
                .iter()
                .any(|row| matches!(row, Row::Apple(_)))
        );
        v.query = "whisper";
        assert!(
            !rows(&v, catalog(), &[])
                .iter()
                .any(|row| matches!(row, Row::Apple(_)))
        );
    }

    #[test]
    fn a_model_the_list_dropped_is_still_listed_as_downloaded() {
        let mut gone = downloaded("canary-180m-flash");
        gone.offered = false;
        let rows = rows(&view(&[]), catalog(), &[gone]);
        assert!(
            rows.iter()
                .any(|row| matches!(row, Row::Card(Card::Downloaded(_, false), _)))
        );
    }
}
