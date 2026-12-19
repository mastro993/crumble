//! The Language select's rows for the picked Transcription Model: a Local Model's languages, or
//! the locales SpeechAnalyzer transcribes, which a remote Provider is asked in too.

use crumble_local_models::Model;

/// A row of the Language select: the Mac's locale, `None`, or one a Model supports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LanguageRow {
    pub(crate) locale: Option<String>,
    pub(crate) name: String,
}

/// The id of the row for the Mac's locale in the select.
pub(super) const SYSTEM: &str = "system";

/// The id a row has in the select: its locale, [`SYSTEM`] for the Mac's.
pub(super) fn row_id(row: &LanguageRow) -> &str {
    row.locale.as_deref().unwrap_or(SYSTEM)
}

/// The rows for the picked Transcription Model, and the row of `stored`, the locale saved: a
/// Local Model's languages, with "Detect automatically" when it can, or else `apple`, the
/// locales SpeechAnalyzer transcribes. A stored locale the Model does not list stays, as an
/// extra row, so its Transcripts say why they fail.
pub(super) fn languages_for(
    stored: Option<&str>,
    local: Option<&Model>,
    apple: &[LanguageRow],
) -> (Vec<LanguageRow>, usize) {
    let mut rows = match local {
        Some(model) => local_language_rows(model),
        None => apple.to_vec(),
    };
    // A Local Model reads only a locale's language, so `it_IT` picks Italian.
    let same = |row: &LanguageRow| match (row.locale.as_deref(), stored) {
        (Some(row), Some(stored)) if local.is_some() => {
            row == stored || Some(row) == stored.split(['_', '-']).next()
        }
        (row, stored) => row == stored,
    };
    let selected = rows.iter().position(same).unwrap_or_else(|| {
        let locale = stored.unwrap_or_default().to_owned();
        let name = match locale.as_str() {
            crumble_transcribe::DETECT => "Detect automatically".to_owned(),
            _ => crumble_transcribe::language_name(&locale),
        };
        rows.push(LanguageRow {
            locale: Some(locale),
            name,
        });
        rows.len() - 1
    });
    (rows, selected)
}

/// "System (<language>)", "Detect automatically" when `model` can, then its languages by name.
fn local_language_rows(model: &Model) -> Vec<LanguageRow> {
    let system = crumble_transcribe::language_name(&crumble_transcribe::current_locale());
    let mut rows = vec![LanguageRow {
        locale: None,
        name: format!("System ({system})"),
    }];
    if model.detects_language {
        rows.push(LanguageRow {
            locale: Some(crumble_transcribe::DETECT.to_owned()),
            name: "Detect automatically".to_owned(),
        });
    }
    let mut languages: Vec<LanguageRow> = (model.languages.iter())
        .map(|code| LanguageRow {
            name: crumble_transcribe::language_name(code),
            locale: Some(code.to_owned()),
        })
        .collect();
    languages.sort_by(|a, b| a.name.cmp(&b.name));
    rows.extend(languages);
    rows
}

/// "System (<language>)", then SpeechAnalyzer's locales by name.
pub(crate) fn apple_language_rows() -> Vec<LanguageRow> {
    let system = crumble_transcribe::language_name(&crumble_transcribe::current_locale());
    let mut locales: Vec<LanguageRow> = crumble_transcribe::supported_locales()
        .into_iter()
        .map(|locale| LanguageRow {
            name: crumble_transcribe::language_name(&locale),
            locale: Some(locale),
        })
        .collect();
    locales.sort_by(|a, b| a.name.cmp(&b.name));
    let mut rows = vec![LanguageRow {
        locale: None,
        name: format!("System ({system})"),
    }];
    rows.extend(locales);
    rows
}

#[cfg(test)]
mod tests {
    use super::{LanguageRow, languages_for};

    fn row(locale: Option<&str>, name: &str) -> LanguageRow {
        LanguageRow {
            locale: locale.map(str::to_owned),
            name: name.to_owned(),
        }
    }

    fn apple() -> Vec<LanguageRow> {
        vec![
            row(None, "System (English)"),
            row(Some("en_US"), "English"),
            row(Some("it_IT"), "Italian"),
        ]
    }

    #[test]
    fn apple_rows_pick_the_stored_locale_or_the_system_one() {
        let (rows, selected) = languages_for(None, None, &apple());
        assert_eq!((rows.len(), selected), (3, 0));
        let (_, selected) = languages_for(Some("it_IT"), None, &apple());
        assert_eq!(selected, 2);
    }

    #[test]
    fn a_stored_locale_the_model_does_not_list_stays_as_an_extra_row() {
        let (rows, selected) = languages_for(Some("xx_XX"), None, &apple());
        assert_eq!((rows.len(), selected), (4, 3));
        assert_eq!(rows[3].locale.as_deref(), Some("xx_XX"));
        let (rows, selected) = languages_for(Some("auto"), None, &apple());
        assert_eq!(rows[selected].name, "Detect automatically");
    }
}
