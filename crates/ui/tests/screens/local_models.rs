//! Settings › Local Models: the list, its filters, and what each row's buttons do.

use super::{draw, has, label_of, labels, now, render};
use crumble_local_models::{Library, Model, ModelFile, catalog, find};
use crumble_ui::{Crumble, SCENES, fixture};
use rune::Runtime;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

type Screen = Runtime<Crumble>;

/// The slugs of the Models whose rows are built, from the top of the list down.
fn cards(runtime: &Screen) -> Vec<String> {
    let mut cards: Vec<(f32, String)> = labels(runtime)
        .into_iter()
        .filter_map(|(key, _)| {
            let slug = key.strip_prefix("local-model-card-")?.to_owned();
            Some((runtime.find(&key)?.1, slug))
        })
        .collect();
    cards.sort_by(|a, b| a.0.total_cmp(&b.0));
    cards.into_iter().map(|(_, slug)| slug).collect()
}

/// Types `query` into the search field.
fn search(runtime: &mut Screen, query: &str) {
    runtime.click("local-models-search");
    runtime.paste(query);
    runtime.frame(1.0 / 60.0);
}

fn size_of(slug: &str) -> u64 {
    find(slug).map_or(0, |model| model.file.size)
}

#[test]
fn local_models_is_the_one_section_of_the_ai_group() {
    let runtime = render("local-models");
    let labels = labels(&runtime);
    assert_eq!(
        label_of(&labels, "settings-nav-local-models").as_deref(),
        Some("Local Models")
    );
    assert!(has(&runtime, "settings-group-label-ai"));
    assert!(has(&runtime, "settings-local-models"), "its section shows");
}

#[test]
fn the_section_shows_its_filters_and_the_downloaded_group_with_apples_model_first() {
    let runtime = render("local-models");
    for key in [
        "local-models-search",
        "local-models-streaming",
        "local-models-language-trigger",
        "local-models-sort-trigger",
        "local-models-label-downloaded",
    ] {
        assert!(has(&runtime, key), "{key}");
    }
    let shown = cards(&runtime);
    assert_eq!(shown[0], "apple");
    // The fixture downloaded two Models and one the list dropped; Recommended puts the more
    // recommended first.
    assert_eq!(
        shown[1..4],
        ["canary-180m-flash", "whisper-medium", "retired-model"]
    );
    assert!(has(&runtime, "local-model-dropped-retired-model"));
    assert!(has(&runtime, "local-models-label-available-to-download"));
}

#[test]
fn only_the_rows_in_view_are_built() {
    let runtime = render("local-models");
    let built = cards(&runtime).len();
    assert!(built > 4, "the first rows are built: {built}");
    assert!(
        built < catalog().len() / 2,
        "{built} of {} Models built",
        catalog().len()
    );
}

#[test]
fn the_model_in_use_says_so_in_use_places_and_every_other_row_offers_use() {
    let runtime = render("local-models");
    assert!(has(&runtime, "local-model-in-use-whisper-medium"));
    assert!(!has(&runtime, "local-model-use-whisper-medium"));
    assert!(has(&runtime, "local-model-use-apple"));
    assert!(has(&runtime, "local-model-use-canary-180m-flash"));
    assert!(!has(&runtime, "local-model-in-use-apple"));
}

#[test]
fn use_makes_a_model_the_transcription_model_and_apples_use_returns_to_apple() {
    let mut runtime = render("local-models");
    runtime.click("local-model-use-canary-180m-flash");
    assert!(has(&runtime, "local-model-in-use-canary-180m-flash"));
    assert!(has(&runtime, "local-model-use-whisper-medium"));
    runtime.click("local-model-use-apple");
    assert!(has(&runtime, "local-model-in-use-apple"));
    assert!(!has(&runtime, "local-model-in-use-canary-180m-flash"));
    assert!(has(&runtime, "local-model-use-canary-180m-flash"));
}

#[test]
fn search_matches_words_of_the_name_and_says_so_when_nothing_matches() {
    let mut runtime = render("local-models");
    search(&mut runtime, "canary 180m");
    assert_eq!(cards(&runtime), ["canary-180m-flash"]);
    assert!(!has(&runtime, "local-models-nothing"));
    runtime.click("local-models-search");
    runtime.paste(" zzz");
    runtime.frame(1.0 / 60.0);
    assert!(cards(&runtime).is_empty());
    assert!(has(&runtime, "local-models-nothing"));
    assert!(has(&runtime, "local-models-credit"), "the credit stays");
}

#[test]
fn search_finds_apples_model_by_its_name() {
    let mut runtime = render("local-models");
    search(&mut runtime, "speechanalyzer");
    assert_eq!(cards(&runtime), ["apple"]);
}

#[test]
fn the_streaming_toggle_keeps_only_models_that_can_stream() {
    let mut runtime = render("local-models");
    runtime.click("local-models-streaming");
    let shown = cards(&runtime);
    assert!(!shown.is_empty());
    for slug in &shown {
        assert!(
            find(slug).is_some_and(|model| model.streaming),
            "{slug} does not stream"
        );
    }
    runtime.click("local-models-streaming");
    assert_eq!(cards(&runtime)[0], "apple", "off again");
}

#[test]
fn a_language_keeps_the_models_that_transcribe_it_and_apple_only_where_its_locales_do() {
    let mut runtime = render("local-models");
    runtime.click("local-models-language-trigger");
    runtime.click("local-models-language-option-ar");
    let shown = cards(&runtime);
    assert!(!shown.is_empty());
    assert!(
        !shown.contains(&"apple".to_owned()),
        "SpeechAnalyzer's locales have no Arabic"
    );
    for slug in &shown {
        let model = find(slug)
            .map(|model| model.languages.clone())
            .unwrap_or_default();
        assert!(model.iter().any(|code| code == "ar"), "{slug}");
    }
    runtime.click("local-models-language-trigger");
    runtime.click("local-models-language-option-*all*");
    assert_eq!(cards(&runtime)[0], "apple");
}

/// The Models of the available group that are built, in the order they show.
fn available(runtime: &Screen) -> Vec<String> {
    let downloaded = [
        "canary-180m-flash",
        "whisper-medium",
        "retired-model",
        "apple",
    ];
    cards(runtime)
        .into_iter()
        .filter(|slug| !downloaded.contains(&slug.as_str()))
        .collect()
}

#[test]
fn sorting_by_size_runs_smallest_first_and_picking_it_again_flips_it() {
    let mut runtime = render("local-models");
    runtime.click("local-models-sort-trigger");
    runtime.click("local-models-sort-option-Size");
    let sizes: Vec<u64> = available(&runtime)
        .iter()
        .map(|slug| size_of(slug))
        .collect();
    assert!(sizes.len() > 3);
    assert!(sizes.windows(2).all(|pair| pair[0] <= pair[1]), "{sizes:?}");
    runtime.click("local-models-sort-trigger");
    runtime.click("local-models-sort-option-Size");
    let sizes: Vec<u64> = available(&runtime)
        .iter()
        .map(|slug| size_of(slug))
        .collect();
    assert!(sizes.windows(2).all(|pair| pair[0] >= pair[1]), "{sizes:?}");
}

#[test]
fn recommended_models_carry_a_star_until_they_are_downloaded() {
    let mut runtime = render("local-models");
    search(&mut runtime, "parakeet unified");
    assert!(has(
        &runtime,
        "local-model-recommended-parakeet-unified-en-0.6b"
    ));
    let labels = labels(&runtime);
    assert_eq!(
        label_of(&labels, "local-model-recommended-parakeet-unified-en-0.6b").as_deref(),
        Some("Recommended")
    );
    assert!(!has(&runtime, "local-model-recommended-whisper-medium"));
}

#[test]
fn a_download_in_progress_reads_its_percentage_and_offers_cancel() {
    let mut runtime = render("local-models");
    search(&mut runtime, "nemotron");
    let labels = labels(&runtime);
    let label = label_of(
        &labels,
        "local-model-progress-nemotron-3.5-asr-streaming-0.6b",
    );
    assert_eq!(
        label.as_deref(),
        Some("Cancel downloading Nemotron Streaming 3.5, 33% done")
    );
    assert!(!has(
        &runtime,
        "local-model-download-nemotron-3.5-asr-streaming-0.6b"
    ));
}

#[test]
fn a_failed_download_says_why_and_offers_download_again() {
    let mut runtime = render("local-models");
    search(&mut runtime, "cohere transcribe");
    assert!(has(
        &runtime,
        "local-model-failure-cohere-transcribe-03-2026"
    ));
    assert!(has(
        &runtime,
        "local-model-download-cohere-transcribe-03-2026"
    ));
}

#[test]
fn leaving_settings_closes_the_delete_alert() {
    // The alert is modal, so Back comes from the menu, not a click.
    let mut state = fixture::state(now());
    let Some((_, apply)) = SCENES
        .iter()
        .find(|(name, _)| *name == "local-models-delete")
    else {
        panic!("no local-models-delete scene");
    };
    apply(&mut state);
    state.go_back();
    state.go_forward();
    let runtime = draw(state);
    assert!(
        has(&runtime, "settings-local-models"),
        "back on Local Models"
    );
    assert!(
        !has(&runtime, "local-models-delete-dialog"),
        "not asked again unasked"
    );
}

#[test]
fn delete_asks_first_and_cancel_keeps_the_model() {
    let mut runtime = render("local-models");
    runtime.click("local-model-delete-canary-180m-flash");
    assert!(has(&runtime, "local-models-delete-dialog"));
    runtime.click("local-models-delete-cancel");
    assert!(!has(&runtime, "local-models-delete-dialog"));
    assert!(has(&runtime, "local-model-card-canary-180m-flash"));
}

#[test]
fn the_alert_for_the_model_in_use_says_apples_model_takes_over() {
    let runtime = render("local-models-delete");
    let dialog = runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("local-models-delete-dialog"))
        .and_then(|element| element.accessible_name);
    assert_eq!(dialog.as_deref(), Some("Delete Whisper Medium?"));
    assert!(has(&runtime, "local-models-delete-confirm"));
}

#[test]
fn a_download_keeps_going_when_settings_closes() {
    let folder = Folder::with_partial("away");
    let mut runtime = over(&folder);
    runtime.click("local-model-download-made-up");
    runtime.click("nav-home");
    let deadline = Instant::now() + Duration::from_secs(20);
    while !folder.0.join("made-up.gguf").exists() {
        assert!(Instant::now() < deadline, "no Model in 20 s");
        std::thread::sleep(Duration::from_millis(10));
        runtime.frame(1.0 / 60.0);
    }
    runtime.click("nav-settings");
    wait_for(&mut runtime, "local-model-use-made-up");
}

#[test]
fn back_into_settings_reads_the_models_folder_again() {
    let folder = Folder::with_partial("back");
    let mut runtime = over(&folder);
    runtime.click("local-model-download-made-up");
    wait_for(&mut runtime, "local-model-use-made-up");
    runtime.click("nav-home");
    // Deleted in Finder while Settings was away.
    let _ = fs::remove_file(folder.0.join("made-up.gguf"));
    runtime.click("nav-back");
    assert!(
        has(&runtime, "local-model-download-made-up"),
        "the Model that is gone is offered again"
    );
    assert!(!has(&runtime, "local-model-use-made-up"));
}

// A download with no network: the Model is made up, and its whole file already sits in the
// `.partial` file an earlier download left, so `Library::download` finds nothing to fetch, checks
// it against its sha256 and moves it into place.
const WEIGHTS: &[u8] = b"crumble test weights";
const SHA256: &str = "c7e3200dd5285d3320b9bda5da05b38170d7263b094198bd54118cf67af13c0d";

fn made_up_model() -> Model {
    Model {
        slug: "made-up".to_owned(),
        name: "Made Up".to_owned(),
        description: "Made up for a test.".to_owned(),
        languages: vec!["en".to_owned()],
        streaming: false,
        detects_language: false,
        rough_timestamps: false,
        accuracy: 50,
        speed: 50,
        recommended: None,
        file: ModelFile {
            repo: "example/none".to_owned(),
            revision: "0".to_owned(),
            filename: "made-up.gguf".to_owned(),
            size: WEIGHTS.len() as u64,
            sha256: SHA256.to_owned(),
        },
    }
}

fn write(dir: &std::path::Path, name: &str, bytes: &[u8]) {
    fs::write(dir.join(name), bytes).unwrap_or_else(|error| panic!("{name}: {error}"));
}

/// A models folder that is removed when dropped.
struct Folder(PathBuf);

impl Folder {
    /// A folder holding the partial file of the made-up Model, which is whole, and the VAD file
    /// the first download would fetch.
    fn with_partial(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("crumble-screens-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap_or_else(|error| panic!("{error}"));
        write(&dir, "made-up.gguf.partial", WEIGHTS);
        fs::write(Library::at(dir.clone()).vad(), b"vad").unwrap_or_else(|error| panic!("{error}"));
        Self(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Settings on Local Models, over `folder`, offering the made-up Model.
fn over(folder: &Folder) -> Screen {
    let mut state = fixture::state(now());
    let Some((_, apply)) = SCENES.iter().find(|(name, _)| *name == "settings-general") else {
        panic!("no settings-general scene");
    };
    apply(&mut state);
    fixture::local_models_in(&mut state, folder.0.clone(), vec![made_up_model()]);
    let mut runtime = draw(state);
    runtime.click("settings-nav-local-models");
    runtime
}

/// Draws frames until the row keyed `key` shows, as a job on another thread lands.
fn wait_for(runtime: &mut Screen, key: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !has(runtime, key) {
        assert!(Instant::now() < deadline, "no {key} in 20 s");
        std::thread::sleep(Duration::from_millis(10));
        runtime.frame(1.0 / 60.0);
    }
}

#[test]
fn a_download_picks_up_the_partial_file_an_earlier_one_left_then_use_and_delete_work() {
    let folder = Folder::with_partial("flow");
    let mut runtime = over(&folder);
    assert_eq!(cards(&runtime), ["apple", "made-up"]);
    assert!(!folder.0.join("made-up.gguf").exists());

    runtime.click("local-model-download-made-up");
    wait_for(&mut runtime, "local-model-use-made-up");
    assert!(folder.0.join("made-up.gguf").exists(), "moved into place");
    assert!(!folder.0.join("made-up.gguf.partial").exists());
    assert!(
        has(&runtime, "local-model-delete-made-up"),
        "now downloaded"
    );
    assert!(!has(&runtime, "local-model-download-made-up"));

    runtime.click("local-model-use-made-up");
    assert!(has(&runtime, "local-model-in-use-made-up"));
    assert!(has(&runtime, "local-model-use-apple"));

    runtime.click("local-model-delete-made-up");
    runtime.click("local-models-delete-confirm");
    assert!(
        !folder.0.join("made-up.gguf").exists(),
        "deleted from the folder"
    );
    assert!(
        has(&runtime, "local-model-download-made-up"),
        "offered again"
    );
    assert!(
        has(&runtime, "local-model-in-use-apple"),
        "deleting the Model in use picks Apple's"
    );
}

#[test]
fn a_download_that_fails_on_its_own_says_why_and_offers_download_again() {
    // The partial file is as long as the Model says but its sha256 is wrong, so the download
    // fails on the check without asking Hugging Face, which this test must not.
    let folder = Folder::with_partial("failure");
    write(&folder.0, "made-up.gguf.partial", b"damaged");
    let mut model = made_up_model();
    model.file.size = 7;
    let mut state = fixture::state(now());
    fixture::local_models_in(&mut state, folder.0.clone(), vec![model]);
    let mut runtime = draw(state);
    runtime.click("nav-settings");
    runtime.click("settings-nav-local-models");
    runtime.click("local-model-download-made-up");
    wait_for(&mut runtime, "local-model-failure-made-up");
    assert!(
        has(&runtime, "local-model-download-made-up"),
        "Download again"
    );
}
