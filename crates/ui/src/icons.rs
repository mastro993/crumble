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
    CHAT = "BubbleChatIcon.svg",
    CHAT_SELECTED = "solid/BubbleChatIcon.svg",
    SETTINGS = "Settings01Icon.svg",
    SETTINGS_SELECTED = "solid/Settings01Icon.svg",
    CHEVRON_LEFT = "ArrowLeft01Icon.svg",
    CHEVRON_RIGHT = "ArrowRight01Icon.svg",
    ACCEPTED = "Tick02Icon.svg",
    MAYBE = "HelpCircleIcon.svg",
    DECLINED = "Cancel01Icon.svg",
    DELEGATED = "ArrowTurnForwardIcon.svg",
    AWAITING = "Clock01Icon.svg",
    VIDEO = "Video01Icon.svg",
}
