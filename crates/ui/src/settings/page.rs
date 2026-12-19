//! The Settings page: the sidebar of sections and the section beside it.

use super::form::{CONTENT_MAX_WIDTH, GROUP_GAP, PAGE_PADDING, TITLE_GAP};
use super::{SettingsSection, calendars, general, models, recording};
use crate::crumble::Crumble;
use crumble_theme::Surfaces;
use rune::{Cx, El, ScrollSpec, TextStyle, col, row, text};
use rune_kit::Kit;
use rune_kit::shell::{SidebarRow, SplitView};

/// A sidebar row's height.
const ROW_HEIGHT: f32 = 30.0;
/// Space between rows.
const ROW_GAP: f32 = 1.0;
/// The page title over the sidebar and over each section.
const TITLE: TextStyle = TextStyle::new(20.0, 600.0).lh(28.0);
/// A sidebar row's name.
const ROW_TITLE: TextStyle = TextStyle::new(15.0, 400.0).lh(20.0);
/// A sidebar group's label.
const GROUP_LABEL: TextStyle = TextStyle::new(15.0, 400.0).lh(20.0);

/// The page: always-open sidebar on the width the Agenda list shares, content beside it. Menus
/// and selects push their popups on `layer`.
pub(crate) fn view(s: &Crumble, _cx: &mut Cx<Crumble>, ui: &Surfaces, layer: &mut Vec<El>) -> El {
    let k = crumble_theme::kit(ui.dark);
    // Settings keeps its sidebar open whatever the shared collapsed state says: it shows the
    // shared width in a pane of its own, and the handle's changes of width go back to
    // `shell.sidebar` without touching whether that is open.
    let mut pane = s.shell.settings_handle;
    pane.set_width(s.shell.sidebar.width());
    SplitView::new(content(s, k, ui, layer))
        .key("page-settings")
        .pane_keys("settings-sidebar", "settings-main", "settings-inspector")
        .grip_keys("settings-grip", "")
        .titlebar(false)
        .flat_main(true)
        .no_background()
        .hide_sidebar_toggle()
        .grip_tab_stop(true)
        .sidebar(
            &pane,
            |s: &mut Crumble| &mut s.shell.sidebar,
            sidebar(s, k, ui),
        )
        .build(k)
}

/// The title, then each group's label over its sections.
fn sidebar(s: &Crumble, k: &Kit, ui: &Surfaces) -> El {
    let mut list = col()
        .key("settings-sidebar-list")
        .w_full()
        .fill(ui.column)
        .h_full()
        .px(12.0)
        .pt(20.0)
        .pb(16.0)
        .gap(16.0)
        .child(
            text("Settings")
                .key("settings-title")
                .font(TITLE)
                .color(ui.ink),
        );
    for (group, sections) in SettingsSection::GROUPS {
        let mut rows = col()
            .key(format!("settings-group-{}", group.to_lowercase()))
            .w_full()
            .gap(ROW_GAP)
            .child(
                text(*group)
                    .key(format!("settings-group-label-{}", group.to_lowercase()))
                    .font(GROUP_LABEL)
                    .color(ui.faint())
                    .pb(3.0),
            );
        for section in *sections {
            rows = rows.child(section_row(s, k, *section));
        }
        list = list.child(rows);
    }
    list
}

fn section_row(s: &Crumble, k: &Kit, section: SettingsSection) -> El {
    SidebarRow::new(section.title())
        .icon(section.icon())
        .selected(s.settings.section == section)
        .height(ROW_HEIGHT)
        .title_style(ROW_TITLE)
        .on_select(move |s: &mut Crumble, _: &mut rune::Tx| s.pick_settings_section(section))
        .build(k)
        .key(format!("settings-nav-{}", section.key()))
}

/// The picked section, scrolling as a whole, title included.
fn content(s: &Crumble, k: &Kit, ui: &Surfaces, layer: &mut Vec<El>) -> El {
    let section = s.settings.section;
    let body = match section {
        SettingsSection::General => general::view(s, k, ui, layer),
        SettingsSection::Calendars => calendars::view(s, k, ui),
        SettingsSection::Recording => recording::view(s, k, ui),
        SettingsSection::Transcription => models::transcription(s, k, ui, layer),
        SettingsSection::Summary => models::summary(s, k, ui, layer),
        SettingsSection::Intelligence => models::intelligence(s, k, ui, layer),
        SettingsSection::Providers => crate::providers::list::view(s, k, ui),
        // rune-migration-9: the Local Models list.
        SettingsSection::LocalModels => Vec::new(),
    };
    let column = col()
        .key(format!("settings-{}", section.key()))
        .w_full()
        .max_w(CONTENT_MAX_WIDTH)
        .child(
            text(section.title())
                .key("settings-section-title")
                .font(TITLE)
                .color(ui.ink),
        )
        .child(col().w_full().mt(TITLE_GAP).gap(GROUP_GAP).children(body));
    col()
        .key("settings-scroll")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(
            row()
                .w_full()
                .justify_center()
                .padding(PAGE_PADDING)
                .child(column),
        )
}
