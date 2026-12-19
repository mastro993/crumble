//! Every scene names each of its buttons for VoiceOver: an icon-only button by its label or
//! tooltip, any other by its text. The name is the one Rune puts in the accessibility tree. Every
//! button also takes keyboard focus, so Tab reaches it.

use super::render;
use crumble_ui::SCENES;
use rune::rune_a11y::Role;

/// The keys of the buttons the scene `scene` draws with no name to read.
fn unnamed_buttons(scene: &str) -> Vec<String> {
    render(scene)
        .accessibility_tree()
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::Button)
        .filter(|(_, node)| node.label().is_none_or(|label| label.trim().is_empty()))
        .map(|(id, node)| {
            node.author_id()
                .map_or_else(|| format!("unkeyed node {id:?}"), str::to_owned)
        })
        .collect()
}

#[test]
fn every_button_in_every_scene_has_a_label() {
    let unnamed: Vec<String> = SCENES
        .iter()
        .flat_map(|(scene, _)| {
            unnamed_buttons(scene)
                .into_iter()
                .map(move |key| format!("{scene}: {key}"))
        })
        .collect();
    assert!(unnamed.is_empty(), "buttons with no label: {unnamed:#?}");
}

/// rune-kit's own buttons that stay off the Tab ring, as on macOS: a scroll strip's overflow
/// arrows, and a text field's inline clear or copy button.
const KIT_POINTER_ONLY: [&str; 3] = ["overflow-start", "overflow-end", "action"];

/// The keys of the buttons the scene `scene` draws that keyboard focus cannot reach. `.on_press`
/// makes an element a button, but only `.focusable(true)` lets Tab reach it.
fn unfocusable_buttons(scene: &str) -> Vec<String> {
    render(scene)
        .elements()
        .into_iter()
        .filter(|element| element.role == "button" && !element.disabled && !element.inert)
        .filter(|element| !element.focusable)
        .filter(|element| {
            !element
                .key
                .as_deref()
                .is_some_and(|key| KIT_POINTER_ONLY.contains(&key))
        })
        .map(|element| element.key.unwrap_or(element.path))
        .collect()
}

#[test]
fn every_button_in_every_scene_takes_keyboard_focus() {
    let unreachable: Vec<String> = SCENES
        .iter()
        .flat_map(|(scene, _)| {
            unfocusable_buttons(scene)
                .into_iter()
                .map(move |key| format!("{scene}: {key}"))
        })
        .collect();
    assert!(
        unreachable.is_empty(),
        "buttons Tab cannot reach: {unreachable:#?}"
    );
}
