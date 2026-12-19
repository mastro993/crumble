//! Every scene names each of its buttons for VoiceOver: an icon-only button by its label or
//! tooltip, any other by its text. The name is the one Rune puts in the accessibility tree.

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
