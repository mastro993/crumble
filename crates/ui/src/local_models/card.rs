//! One Model's row in the Local Models list: its name, starred when Handy recommends it, with its
//! badge at the top right, what it is, then its accuracy and speed and its details, with its size
//! and buttons at the bottom right. The rows of a group share one card, each drawing its part.

use super::progress::{self, BUTTON_HEIGHT, BUTTON_WIDTH};
use super::rows::{Card, Place};
use crate::crumble::Crumble;
use crate::icons;
use crumble_local_models::{Model, size_label};
use crumble_theme::Surfaces;
use rune::{El, IntoPressHandler, col, el, icon, row, text};
use rune_kit::{
    Badge, BadgeVariant, Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit,
};

/// A card's corner radius.
const RADIUS: f32 = 12.0;
/// Space between a row's edge and its content, at the sides.
const PADDING_X: f32 = 16.0;
/// Space above and below a row's content.
const PADDING_Y: f32 = 13.0;
/// Height of the line between a row's scores and its details.
const DIVIDER_HEIGHT: f32 = 12.0;
/// Size of the star after a recommended Model's name.
const STAR_SIZE: f32 = 12.0;
/// Diameter of a score's dot.
const DOT_SIZE: f32 = 5.0;
/// How many dots a score has.
const DOTS: u8 = 5;
/// Strength of the hairline between rows, a step fainter than the card's edge.
const HAIRLINE_ALPHA: f32 = 0.5;

/// A row's parts, before it is drawn.
struct Parts {
    /// Tells the row's elements apart from other rows'.
    key: String,
    name: String,
    /// Whether a star after the name says Handy recommends it.
    recommended: bool,
    /// Whether a sync dropped the Model from the list.
    dropped: bool,
    details: Vec<String>,
    description: String,
    failure: Option<String>,
    scores: Option<(u8, u8)>,
    actions: Vec<El>,
}

/// The row of a Local Model.
pub(super) fn model(s: &Crumble, k: &Kit, ui: &Surfaces, card: &Card, place: Place) -> El {
    let (model, downloaded, offered) = match card {
        Card::Downloaded(model, offered) => (&**model, true, *offered),
        Card::Available(model) => (&**model, false, true),
    };
    let parts = Parts {
        key: model.slug.clone(),
        name: model.name.clone(),
        recommended: model.recommended.is_some() && !downloaded,
        dropped: !offered,
        details: details(model),
        description: model.description.clone(),
        failure: s.local_models.failures.get(&model.slug).cloned(),
        scores: Some((model.accuracy, model.speed)),
        actions: actions(s, k, ui, model, downloaded),
    };
    frame(parts, k, ui, place)
}

/// The row of Apple's built-in Model, which needs no download and cannot be deleted.
pub(super) fn apple(s: &Crumble, k: &Kit, ui: &Surfaces, place: Place) -> El {
    let action = if s.apple_model_in_use() {
        in_use(k, "apple")
    } else {
        use_button(
            k,
            "local-model-use-apple",
            "Apple SpeechAnalyzer",
            |s: &mut Crumble| s.use_apple_model(),
        )
    };
    let parts = Parts {
        key: "apple".to_owned(),
        name: "Apple SpeechAnalyzer".to_owned(),
        recommended: false,
        dropped: false,
        details: vec!["Built into macOS".to_owned()],
        description: "Built into macOS, which downloads each language's model when first needed."
            .to_owned(),
        failure: None,
        scores: None,
        actions: vec![action],
    };
    frame(parts, k, ui, place)
}

/// The Model's size, then Download, which shows the download's progress once pressed, or Delete
/// and Use, or In use in Use's place.
fn actions(s: &Crumble, k: &Kit, ui: &Surfaces, model: &Model, downloaded: bool) -> Vec<El> {
    let slug = model.slug.clone();
    let size = text(size_label(model.file.size))
        .font(k.ty.small)
        .color(ui.faint());
    if let Some(download) = s.local_models.downloads.get(&slug) {
        let held = (download.held, download.total);
        return vec![size, progress::view(k, ui, &slug, &model.name, held)];
    }
    if !downloaded {
        let button = Button::new("Download")
            .variant(ButtonVariant::Contrast)
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut Crumble| {
                if let Some(model) = s.local_models.model(&slug) {
                    s.download_local_model(&model);
                }
            })
            .build(k)
            .w(BUTTON_WIDTH)
            .label(format!("Download {}", model.name))
            .key(format!("local-model-download-{}", model.slug));
        return vec![size, button];
    }
    let delete = {
        let slug = slug.clone();
        let label = format!("Delete {}", model.name);
        IconButton::new(&icons::DELETE)
            .variant(IconButtonVariant::GhostMuted)
            .control_size(ControlSize::Small)
            .label(label.clone())
            .help(label)
            .on_press(move |s: &mut Crumble| s.ask_to_delete_local_model(&slug))
            .build(k)
            .key(format!("local-model-delete-{}", model.slug))
    };
    let use_it = if s.local_model_in_use(&slug) {
        in_use(k, &slug)
    } else {
        let (use_slug, key) = (slug.clone(), format!("local-model-use-{slug}"));
        use_button(k, &key, &model.name, move |s: &mut Crumble| {
            s.use_local_model(&use_slug)
        })
    };
    vec![size, delete, use_it]
}

/// Use, as wide as Download.
fn use_button<M>(k: &Kit, key: &str, name: &str, press: impl IntoPressHandler<M>) -> El {
    Button::new("Use")
        .variant(ButtonVariant::Outline)
        .control_size(ControlSize::Small)
        .on_press(press)
        .build(k)
        .w(BUTTON_WIDTH)
        .label(format!("Use {name}"))
        .key(key)
}

/// In use, with a check, where Use would be and as wide.
fn in_use(k: &Kit, key: &str) -> El {
    let badge = Badge::new("In use")
        .variant(BadgeVariant::Success)
        .icon(&icons::CHECK)
        .build(k);
    row()
        .key(format!("local-model-in-use-{key}"))
        .w(BUTTON_WIDTH)
        .h(BUTTON_HEIGHT)
        .center()
        .child(badge)
}

/// What each model's details line says: its languages, streaming, whether its times are rough.
fn details(model: &Model) -> Vec<String> {
    let languages = match model.languages.as_slice() {
        [only] => format!("{} only", crumble_transcribe::language_name(only)),
        all => format!("{} languages", all.len()),
    };
    let mut details = vec![languages];
    if model.streaming {
        details.push("Streaming".to_owned());
    }
    if model.rough_timestamps {
        details.push("Rough timestamps".to_owned());
    }
    details
}

/// Rounds a score from 0 to 100 to how many of the five dots are filled.
fn filled_dots(score: u8) -> u8 {
    ((u16::from(score.min(100)) * u16::from(DOTS) + 50) / 100) as u8
}

/// A score as its label and five dots.
fn score(k: &Kit, ui: &Surfaces, key: &str, label: &str, score: u8) -> El {
    let filled = filled_dots(score);
    let dots = (0..DOTS).fold(row().gap(2.0), |dots, dot| {
        let color = if dot < filled {
            ui.primary
        } else {
            ui.ink.alpha(0.1)
        };
        dots.child(
            el().key(format!("local-model-{label}-{key}-dot-{dot}"))
                .size(DOT_SIZE, DOT_SIZE)
                .radius(DOT_SIZE / 2.0)
                .fill(color),
        )
    });
    row()
        .gap(6.0)
        .center_y()
        .child(text(label).font(k.ty.small).color(ui.faint()))
        .child(
            dots.key(format!("local-model-{label}-{key}"))
                .label(format!("{label} {score} of 100")),
        )
}

/// A row in its group's card: the card's edge at its sides, its top and corners on the first row
/// and its bottom on the last, and a hairline above every row but the first.
fn frame(parts: Parts, k: &Kit, ui: &Surfaces, place: Place) -> El {
    let key = parts.key;
    let mut name = row().gap(4.0).center_y().shrink().child(
        text(parts.name)
            .font(k.ty.ui_medium)
            .color(ui.ink)
            .truncate(),
    );
    if parts.recommended {
        name = name.child(
            icon(&icons::STAR, STAR_SIZE)
                .color(ui.muted)
                .key(format!("local-model-recommended-{key}"))
                .label("Recommended")
                .help("Recommended"),
        );
    }
    let mut top = row().gap(10.0).center_y().child(name);
    if parts.dropped {
        top = top.child(el().grow(1.0).shrink_by(0.0));
        top = top.child(
            Badge::new("No longer offered")
                .variant(BadgeVariant::Warning)
                .build(k)
                .key(format!("local-model-dropped-{key}")),
        );
    }

    let mut bottom = row().gap(16.0).mt(6.0).center_y();
    if let Some((accuracy, speed)) = parts.scores {
        bottom = bottom
            .child(
                row()
                    .gap(16.0)
                    .child(score(k, ui, &key, "Accuracy", accuracy))
                    .child(score(k, ui, &key, "Speed", speed)),
            )
            .child(el().w(1.0).h(DIVIDER_HEIGHT).fill(ui.edge));
    }
    bottom = bottom
        .child(
            text(parts.details.join("  ·  "))
                .font(k.ty.small)
                .color(ui.faint())
                .truncate()
                .grow(1.0)
                .shrink(),
        )
        .child(row().gap(6.0).center_y().children(parts.actions));

    let mut content = col().w_full().px(PADDING_X).py(PADDING_Y).child(top).child(
        text(parts.description)
            .font(k.ty.ui)
            .color(ui.muted)
            .wrap()
            .mt(2.0),
    );
    if let Some(failure) = parts.failure {
        content = content.child(
            text(failure)
                .font(k.ty.small)
                .color(ui.danger)
                .wrap()
                .mt(2.0)
                .key(format!("local-model-failure-{key}")),
        );
    }
    content = content.child(bottom);

    let (above, below) = (
        if place.first { RADIUS } else { 0.0 },
        if place.last { RADIUS } else { 0.0 },
    );
    let edge = [f32::from(place.first), 1.0, f32::from(place.last), 1.0];
    let mut card = col()
        .key(format!("local-model-card-{key}"))
        .w_full()
        .fill(ui.card)
        .corners([above, above, below, below])
        .border_sides(edge, ui.edge);
    if !place.first {
        card = card.child(el().w_full().h(1.0).fill(ui.edge.alpha(HAIRLINE_ALPHA)));
    }
    card.child(content)
}

#[cfg(test)]
mod tests {
    use super::filled_dots;

    #[test]
    fn a_score_rounds_to_the_nearest_dot() {
        assert_eq!(filled_dots(0), 0);
        assert_eq!(filled_dots(9), 0);
        assert_eq!(filled_dots(10), 1);
        assert_eq!(filled_dots(50), 3);
        assert_eq!(filled_dots(72), 4);
        assert_eq!(filled_dots(100), 5);
        assert_eq!(filled_dots(255), 5);
    }
}
