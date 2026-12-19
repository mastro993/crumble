//! The parts of the Settings page, listed in its sidebar.

use crate::icons;
use rune::Icon;

/// A part of the Settings page. Each is one sidebar row, listed in [`SettingsSection::GROUPS`],
/// so adding a section is one variant, one entry there, and an arm in `title`, `icon` and the
/// page's content.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SettingsSection {
    #[default]
    General,
    Calendars,
    Recording,
    Transcription,
    Summary,
    Intelligence,
    Providers,
    LocalModels,
}

impl SettingsSection {
    /// The sidebar's groups, each a label over its sections, in the order they show.
    pub(crate) const GROUPS: &'static [(&'static str, &'static [Self])] = &[
        ("App", &[Self::General, Self::Calendars, Self::Recording]),
        (
            "AI",
            &[
                Self::Transcription,
                Self::Summary,
                Self::Intelligence,
                Self::Providers,
                Self::LocalModels,
            ],
        ),
    ];

    /// The section's name, in the sidebar and over its settings.
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Calendars => "Calendars",
            Self::Recording => "Recording",
            Self::Transcription => "Transcription",
            Self::Summary => "Summary",
            Self::Intelligence => "Intelligence",
            Self::Providers => "Providers",
            Self::LocalModels => "Local Models",
        }
    }

    /// The key of the section's sidebar row, and of its content.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Calendars => "calendars",
            Self::Recording => "recording",
            Self::Transcription => "transcription",
            Self::Summary => "summary",
            Self::Intelligence => "intelligence",
            Self::Providers => "providers",
            Self::LocalModels => "local-models",
        }
    }

    pub(crate) fn icon(self) -> &'static Icon {
        match self {
            Self::General => &icons::SETTINGS,
            Self::Calendars => &icons::CALENDARS,
            Self::Recording => &icons::MIC,
            Self::Transcription => &icons::VOICE,
            Self::Summary => &icons::PENCIL,
            Self::Intelligence => &icons::AI_BRAIN,
            Self::Providers => &icons::GLOBE,
            Self::LocalModels => &icons::CHIP,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SettingsSection;

    #[test]
    fn settings_opens_on_general_and_lists_each_section_once() {
        assert_eq!(SettingsSection::default(), SettingsSection::General);
        let listed: Vec<_> = SettingsSection::GROUPS
            .iter()
            .flat_map(|(_, sections)| sections.iter().copied())
            .collect();
        assert_eq!(
            listed,
            [
                SettingsSection::General,
                SettingsSection::Calendars,
                SettingsSection::Recording,
                SettingsSection::Transcription,
                SettingsSection::Summary,
                SettingsSection::Intelligence,
                SettingsSection::Providers,
                SettingsSection::LocalModels,
            ]
        );
    }

    #[test]
    fn the_app_group_holds_general_calendars_and_recording_in_order() {
        let (label, sections) = SettingsSection::GROUPS[0];
        assert_eq!(label, "App");
        let titles: Vec<_> = sections.iter().map(|section| section.title()).collect();
        assert_eq!(titles, ["General", "Calendars", "Recording"]);
    }

    #[test]
    fn the_ai_group_holds_the_jobs_providers_and_local_models_in_order() {
        let (label, sections) = SettingsSection::GROUPS[1];
        assert_eq!(label, "AI");
        let titles: Vec<_> = sections.iter().map(|section| section.title()).collect();
        assert_eq!(
            titles,
            [
                "Transcription",
                "Summary",
                "Intelligence",
                "Providers",
                "Local Models"
            ]
        );
    }
}
