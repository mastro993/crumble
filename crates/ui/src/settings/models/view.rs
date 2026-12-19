//! Drawing the Transcription, Summary and Intelligence sections: their Provider and Model
//! selects, who gets what, and the links to more Models and to Settings › Providers.

use super::choices::{local_model_choices, model_choices};
use super::languages::{SYSTEM, languages_for, row_id};
use super::rows::provider_rows;
use crate::crumble::Crumble;
use crate::providers::{logo, saved_model};
use crate::settings::SettingsSection;
use crate::settings::form::{FIELD_WIDTH, group, hint, setting, status};
use crumble_remote::{Job, Provider};
use crumble_summarize::Availability;
use crumble_theme::Surfaces;
use rune::{El, Tx, row};
use rune_kit::{
    Button, ButtonVariant, Combobox, ComboboxOption, ControlSize, Kit, Link, Select,
    SelectAppearance, SelectOption,
};

/// Side of the logo before a Provider's name in a select.
const LOGO_SIZE: f32 = 16.0;
/// What a typed Model's row is keyed by, followed by the typed text.
pub(super) const USE_PREFIX: &str = "\u{1}use:";

/// The name of `job`'s Provider select.
fn provider_title(job: Job) -> &'static str {
    match job {
        Job::Transcription => "Transcription Provider",
        Job::Summary => "Summary Provider",
        Job::Intelligence => "Intelligence Provider",
    }
}

/// The name of `job`'s Model select.
fn model_title(job: Job) -> &'static str {
    match job {
        Job::Transcription => "Transcription Model",
        Job::Summary => "Summary Model",
        Job::Intelligence => "Intelligence Model",
    }
}

/// The key of `job`'s section parts.
fn job_key(job: Job) -> &'static str {
    match job {
        Job::Transcription => "transcription",
        Job::Summary => "summary",
        Job::Intelligence => "intelligence",
    }
}

/// The Transcription section: the Transcription Model, its language, and transcribing every
/// Recording without a Transcript, which nothing else does on its own.
pub(crate) fn transcription(s: &Crumble, k: &Kit, ui: &Surfaces, layer: &mut Vec<El>) -> Vec<El> {
    let job = Job::Transcription;
    let links = row()
        .gap(12.0)
        .child(link(
            k,
            "transcription-get-models",
            "Get more Models",
            |s, _| s.open_settings(SettingsSection::LocalModels),
        ))
        .child(add_provider(k, "transcription-add-provider"));
    let lines = vec![
        hint(
            k,
            ui,
            "transcription-provider-hint",
            "Local Models keep the audio on this Mac. Remote Providers receive the Recording's audio.",
        ),
        links,
    ];
    let mut rows = vec![setting(
        k,
        ui,
        "settings-transcription-provider-row",
        "Provider",
        lines,
        provider_select(s, k, ui, layer, job),
    )];
    rows.extend(model_row(s, k, ui, layer, job));
    rows.push(setting(
        k,
        ui,
        "settings-language-row",
        "Language",
        vec![hint(
            k,
            ui,
            "language-hint",
            "The language Recordings are spoken in.",
        )],
        language_select(s, k, layer),
    ));
    vec![
        group(ui, "settings-transcription-model", Some("Model"), rows),
        recordings(s, k, ui),
    ]
}

/// The Recordings group: how many have no Transcript, and Transcribe all.
fn recordings(s: &Crumble, k: &Kit, ui: &Surfaces) -> El {
    let untranscribed = s.untranscribed_count();
    let provider = s
        .picked_provider(Job::Transcription)
        .unwrap_or(Provider::Apple);
    let title = match untranscribed {
        0 => "Every Recording has a Transcript.".to_owned(),
        1 => "1 Recording has no Transcript.".to_owned(),
        count => format!("{count} Recordings have no Transcript."),
    };
    let line = format!(
        "Recordings are transcribed when they stop. Transcribe all uses {}.",
        transcriber_name(s, provider)
    );
    let button = Button::new("Transcribe all")
        .variant(ButtonVariant::Outline)
        .control_size(ControlSize::Small)
        .disabled(untranscribed == 0 || !s.ready_for(provider, Job::Transcription))
        .on_press(|s: &mut Crumble, _: &mut Tx| s.transcribe_untranscribed())
        .build(k)
        .key("transcription-transcribe-all");
    let row = setting(
        k,
        ui,
        "settings-transcribe-all-row",
        &title,
        vec![hint(k, ui, "transcribe-all-hint", &line)],
        button,
    );
    group(
        ui,
        "settings-transcription-recordings",
        Some("Recordings"),
        vec![row],
    )
}

/// What `provider` is called where the user picks it to transcribe: the picked Local Model's
/// name for Local Models.
fn transcriber_name(s: &Crumble, provider: Provider) -> String {
    match provider {
        Provider::Local => (s.picked_local_model())
            .map_or("a Local Model", |downloaded| downloaded.model.name.as_str())
            .to_owned(),
        _ => provider.name().to_owned(),
    }
}

/// The Summary section: the Summary Model's Provider and Model, and who gets the Transcript's
/// text.
pub(crate) fn summary(s: &Crumble, k: &Kit, ui: &Surfaces, layer: &mut Vec<El>) -> Vec<El> {
    chat_section(
        s,
        k,
        ui,
        layer,
        Job::Summary,
        "Remote Providers receive the Transcript's text.",
    )
}

/// The Intelligence section: the Provider and Model Crumble's Chat talks to.
pub(crate) fn intelligence(s: &Crumble, k: &Kit, ui: &Surfaces, layer: &mut Vec<El>) -> Vec<El> {
    chat_section(
        s,
        k,
        ui,
        layer,
        Job::Intelligence,
        "The Model Crumble's Chat talks to. Remote Providers receive what you ask.",
    )
}

/// A section of one Model group, which Apple's Model and remote Providers do `job` for.
fn chat_section(
    s: &Crumble,
    k: &Kit,
    ui: &Surfaces,
    layer: &mut Vec<El>,
    job: Job,
    description: &str,
) -> Vec<El> {
    let name = job_key(job);
    let mut lines = vec![hint(k, ui, format!("{name}-provider-hint"), description)];
    let models = &s.settings.models;
    if let Some(reason) = models.apple.reason() {
        lines.push(hint(
            k,
            ui,
            format!("{name}-apple-unavailable"),
            &format!("Apple isn't available: {reason}"),
        ));
    }
    lines.push(add_provider(k, &format!("{name}-add-provider")));
    let mut rows = vec![setting(
        k,
        ui,
        format!("settings-{name}-provider-row"),
        "Provider",
        lines,
        provider_select(s, k, ui, layer, job),
    )];
    rows.extend(model_row(s, k, ui, layer, job));
    vec![group(
        ui,
        format!("settings-{name}-model"),
        Some("Model"),
        rows,
    )]
}

/// `job`'s Provider select: Apple's, Local Models' for Transcripts, and each remote Provider
/// set up for it, each led by its logo.
fn provider_select(s: &Crumble, k: &Kit, ui: &Surfaces, layer: &mut Vec<El>, job: Job) -> El {
    let picked = s.picked_provider(job);
    let apple_runs = s.settings.models.apple == Availability::Available;
    let local_models = !s.local_models.downloaded().is_empty();
    let (rows, selected) = provider_rows(
        job,
        apple_runs,
        local_models,
        &s.set_up_remotes(job),
        picked,
    );
    let options: Vec<SelectOption> = (rows.iter())
        .map(|row| {
            let option = SelectOption::new(row.provider.id(), row.provider.name());
            let option = option.disabled(row.disabled);
            match row.description {
                Some(description) => option.detail(description),
                None => option,
            }
        })
        .collect();
    let ink = ui.ink;
    let current = selected.map(|index| rows[index].provider);
    let mut select = Select::options(format!("settings-{}-provider", job_key(job)), options)
        .current(current.map(Provider::id))
        .placeholder("Choose a Provider")
        .label(provider_title(job))
        .appearance(SelectAppearance::Field)
        .width(FIELD_WIDTH)
        .open_state(
            &s.settings.models.picker(job).provider,
            move |s: &mut Crumble| &mut s.settings.models.picker_mut(job).provider,
        )
        .option_leading(move |option| {
            Provider::from_id(option.id).map(|provider| logo::mark(provider, LOGO_SIZE, ink))
        })
        .on_choose(move |s: &mut Crumble, id: &str, _: &mut Tx| {
            if let Some(provider) = Provider::from_id(id) {
                s.pick_job_provider(job, provider);
            }
        });
    if let Some(provider) = current {
        select = select.leading(logo::mark(provider, LOGO_SIZE, ink));
    }
    select.build(k, layer)
}

/// The Model row under `job`'s Provider select, while a remote Provider or Local Models are
/// picked in it, saying why the Provider's Models couldn't be listed when they couldn't.
fn model_row(s: &Crumble, k: &Kit, ui: &Surfaces, layer: &mut Vec<El>, job: Job) -> Option<El> {
    let provider = s.picked_provider(job)?;
    let key = format!("settings-{}-model-row", job_key(job));
    if provider == Provider::Local {
        let none = s.local_models.downloaded().is_empty();
        let lines = none
            .then(|| hint(k, ui, "local-model-none", "No Local Model is downloaded."))
            .into_iter()
            .collect();
        return Some(setting(
            k,
            ui,
            key,
            "Model",
            lines,
            local_model_select(s, k, layer),
        ));
    }
    let remote = provider.remote()?;
    let settings = s.store.provider(provider.id());
    let (models, selected) = model_choices(
        remote,
        job,
        saved_model(&settings, job),
        s.providers.listed(provider),
    );
    let failure = (s.listing_failure(provider)).map(|why| {
        status(
            k,
            format!("{}-listing-failure", job_key(job)),
            &format!("Couldn't list its Models. {why}"),
            ui.danger,
        )
    });
    let control = model_select(s, k, layer, job, &models, selected);
    Some(setting(
        k,
        ui,
        key,
        "Model",
        failure.into_iter().collect(),
        control,
    ))
}

/// A remote Provider's Model combo box: the `models` it lists, and a last row for a Model typed
/// in its search field that none of them is.
fn model_select(
    s: &Crumble,
    k: &Kit,
    layer: &mut Vec<El>,
    job: Job,
    models: &[String],
    selected: Option<usize>,
) -> El {
    let state = &s.settings.models.picker(job).model;
    let query = state.search().text.trim().to_lowercase();
    let typed = state.search().text.trim().to_owned();
    let mut options: Vec<ComboboxOption> = (models.iter())
        .filter(|model| model.to_lowercase().contains(&query))
        .map(|model| ComboboxOption::new(model, model))
        .collect();
    let exists = models.iter().any(|model| model.to_lowercase() == query);
    if !typed.is_empty() && !exists {
        options.push(ComboboxOption::new(
            format!("{USE_PREFIX}{typed}"),
            format!("Use “{typed}”"),
        ));
    }
    let current = selected.map(|index| models[index].as_str());
    Combobox::new(
        format!("settings-{}-model", job_key(job)),
        state,
        &options,
        move |s: &mut Crumble| &mut s.settings.models.picker_mut(job).model,
    )
    .external_filter(true)
    .current(current)
    .current_label(current)
    .placeholder("Choose a Model")
    .search_placeholder("Search or type a Model")
    .label(model_title(job))
    .width(FIELD_WIDTH)
    .on_choose(move |s: &mut Crumble, id: &str, _: &mut Tx| {
        let model = id.strip_prefix(USE_PREFIX).unwrap_or(id);
        let picked = s
            .picked_provider(job)
            .filter(|picked| picked.remote().is_some());
        if let Some(provider) = picked {
            s.set_provider_model(provider, job, model);
        }
    })
    .build(k, layer)
}

/// The Local Model select: each downloaded Local Model by name.
fn local_model_select(s: &Crumble, k: &Kit, layer: &mut Vec<El>) -> El {
    let (items, selected) = local_model_choices(s.local_models.downloaded(), s.store.local_model());
    let options: Vec<SelectOption> = (items.iter())
        .map(|(slug, name)| SelectOption::new(slug, name))
        .collect();
    Select::options("settings-local-model", options)
        .current(selected.map(|index| items[index].0.as_str()))
        .placeholder("Choose a Model")
        .label(model_title(Job::Transcription))
        .appearance(SelectAppearance::Field)
        .width(FIELD_WIDTH)
        .open_state(&s.settings.models.local_model, |s: &mut Crumble| {
            &mut s.settings.models.local_model
        })
        .on_choose(|s: &mut Crumble, id: &str, _: &mut Tx| s.pick_local_model(id))
        .build(k, layer)
}

/// The Language combo box, of the picked Transcription Model's languages.
fn language_select(s: &Crumble, k: &Kit, layer: &mut Vec<El>) -> El {
    let local = s.picked_local_model().map(|downloaded| &downloaded.model);
    let local = local.filter(|_| s.picked_provider(Job::Transcription) == Some(Provider::Local));
    let (rows, selected) = languages_for(
        s.store.transcription_locale(),
        local,
        &s.settings.models.apple_languages,
    );
    let options: Vec<ComboboxOption> = (rows.iter())
        .map(|row| ComboboxOption::new(row_id(row), &row.name))
        .collect();
    Combobox::new(
        "settings-language",
        &s.settings.models.language,
        &options,
        |s: &mut Crumble| &mut s.settings.models.language,
    )
    .current(Some(row_id(&rows[selected])))
    .placeholder("Choose a Language")
    .search_placeholder("Search languages")
    .label("Language")
    .width(FIELD_WIDTH)
    .on_choose(|s: &mut Crumble, id: &str, _: &mut Tx| {
        s.pick_language((id != SYSTEM).then_some(id));
    })
    .build(k, layer)
}

/// A link, `key`ed.
fn link(k: &Kit, key: &'static str, label: &'static str, press: fn(&mut Crumble, &mut Tx)) -> El {
    Link::new(label).on_press(press).build(k).key(key)
}

/// "Add a Provider", which opens Settings › Providers.
fn add_provider(k: &Kit, key: &str) -> El {
    Link::new("Add a Provider")
        .on_press(|s: &mut Crumble, _: &mut Tx| s.open_settings(SettingsSection::Providers))
        .build(k)
        .key(key.to_owned())
}
