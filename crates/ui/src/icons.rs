//! The Hugeicons Crumble draws, as Rune icons: outline for every state, solid for a selected
//! rail button. The files sit in `assets/hugeicons`.

use rune::Icon;

macro_rules! icons {
    ($($name:ident = $file:literal),* $(,)?) => {
        $(pub(crate) static $name: Icon = Icon::svg(
            stringify!($name),
            include_str!(concat!("../../../assets/hugeicons/", $file)),
        );)*
    };
}

icons! {
    HOME = "Home01Icon.svg",
    HOME_SELECTED = "solid/Home01Icon.svg",
    AGENDA = "NotebookTabsIcon.svg",
    AGENDA_SELECTED = "solid/NotebookTabsIcon.svg",
    CALENDAR = "Calendar03Icon.svg",
    CALENDAR_SELECTED = "solid/Calendar03Icon.svg",
    CALENDARS = "CalendarsIcon.svg",
    CALENDARS_SELECTED = "solid/CalendarsIcon.svg",
    CHAT = "BubbleChatIcon.svg",
    CHAT_SELECTED = "solid/BubbleChatIcon.svg",
    SETTINGS = "Settings01Icon.svg",
    SETTINGS_SELECTED = "solid/Settings01Icon.svg",
    MIC = "Mic01Icon.svg",
    PENCIL = "PencilEdit01Icon.svg",
    PAINT_BOARD = "PaintBoardIcon.svg",
    ARROW_UP = "ArrowUp01Icon.svg",
    ARROW_DOWN = "ArrowDown01Icon.svg",
    TICK = "Tick02Icon.svg",
    CHEVRON_LEFT = "ArrowLeft01Icon.svg",
    CHEVRON_RIGHT = "ArrowRight01Icon.svg",
    CANCEL = "Cancel01Icon.svg",
    AI_BRAIN = "AiBrain01Icon.svg",
    CPU = "CpuIcon.svg",
    VOICE = "VoiceIcon.svg",
    SEARCH = "Search01Icon.svg",
    STAR = "solid/StarIcon.svg",
    DELETE = "Delete02Icon.svg",
    AUDIO_WAVE = "AudioWave01Icon.svg",
    GLOBE = "Globe02Icon.svg",
    SORT_ASCENDING = "Sorting02Icon.svg",
    SORT_DESCENDING = "Sorting01Icon.svg",
}
