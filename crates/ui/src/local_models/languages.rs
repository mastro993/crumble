//! The language filter's choices: "All languages", then every language a listed Model
//! transcribes, by name.

use crumble_local_models::catalog;
use rune_kit::ComboboxOption;
use std::sync::LazyLock;

/// The id of "All languages", which no ISO 639 code can be.
pub(super) const ALL: &str = "*all*";

/// Every choice, "All languages" first, the rest in alphabetical order of their names. Named once,
/// as asking the Mac for every language's name takes a moment.
pub(super) fn options() -> &'static [ComboboxOption] {
    static OPTIONS: LazyLock<Vec<ComboboxOption>> = LazyLock::new(|| {
        let mut codes: Vec<&str> = catalog()
            .iter()
            .flat_map(|model| model.languages.iter().map(String::as_str))
            .collect();
        codes.sort_unstable();
        codes.dedup();
        let mut languages: Vec<(String, &str)> = codes
            .into_iter()
            .map(|code| (crumble_transcribe::language_name(code), code))
            .collect();
        languages.sort();
        let mut options = vec![ComboboxOption::new(ALL, "All languages")];
        options.extend(
            languages
                .into_iter()
                .map(|(name, code)| ComboboxOption::new(code, name)),
        );
        options
    });
    &OPTIONS
}

/// The picked choice's id for the language filter `code`.
pub(super) fn id_of(code: Option<&str>) -> &str {
    code.unwrap_or(ALL)
}

/// The language filter an id stands for: `None` for every language.
pub(super) fn code_of(id: &str) -> Option<String> {
    (id != ALL).then(|| id.to_owned())
}

/// The picked choice's name, as the combo box shows it.
pub(super) fn name_of(code: Option<&str>) -> String {
    let id = id_of(code);
    options()
        .iter()
        .find(|option| option.id == id)
        .map_or_else(|| id.to_owned(), |option| option.label.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_languages_comes_first_then_each_language_once_by_name() {
        let options = options();
        assert_eq!(options[0].id, ALL);
        assert_eq!(options[0].label, "All languages");
        let mut ids: Vec<&str> = options.iter().map(|option| option.id.as_str()).collect();
        let listed = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), listed, "each language once");
        let names: Vec<&String> = options[1..].iter().map(|option| &option.label).collect();
        assert!(names.windows(2).all(|pair| pair[0] <= pair[1]));
    }

    #[test]
    fn an_id_stands_for_its_language_and_all_for_none() {
        assert_eq!(code_of(ALL), None);
        assert_eq!(code_of("it").as_deref(), Some("it"));
        assert_eq!(id_of(None), ALL);
        assert_eq!(id_of(Some("it")), "it");
        assert_eq!(name_of(None), "All languages");
    }
}
