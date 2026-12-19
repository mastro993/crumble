//! The Summary tab: the job's progress, why it failed, an offer to summarize a Transcript no job
//! took, or the Summary rendered as Markdown and who made it.

use crate::crumble::Crumble;
use crate::provider_reads::SettingsTarget;
use crate::transcription::view::{action, line, percent, status_text};
use crumble_notes::Note;
use crumble_remote::Provider;
use crumble_theme::{Surfaces, kit};
use rune::{El, col, text};
use rune_kit::{Markdown, Progress};

/// Space around the tab's content inside the card.
const PADDING: f32 = 12.0;

pub(crate) const TAB_KEY: &str = "summary";
pub(crate) const PROGRESS_KEY: &str = "summary-progress";
pub(crate) const RETRY_KEY: &str = "summary-retry";
pub(crate) const START_KEY: &str = "summary-start";
pub(crate) const SETTINGS_KEY: &str = "summary-settings";
pub(crate) const TEXT_KEY: &str = "summary-text";
pub(crate) const BY_KEY: &str = "summary-by";

/// The Summary tab of the shown `note`.
pub(crate) fn tab(s: &Crumble, ui: &Surfaces, note: &Note) -> El {
    let k = kit(ui.dark);
    let body = col().key(TAB_KEY).w_full().gap(12.0).padding(PADDING);
    let summarization = &s.summarization;
    if let Some(job) = summarization.job(&note.id) {
        let status = match job.fraction {
            Some(fraction) => format!("Summarizing… {}", percent(fraction)),
            None => "Summarizing…".to_owned(),
        };
        return body
            .gap(8.0)
            .child(status_text(k, ui, status))
            .child(Progress::new(job.fraction).build(k).key(PROGRESS_KEY));
    }
    if summarization.busy(&note.id) {
        return body.child(status_text(k, ui, "Waiting to summarize…".to_owned()));
    }
    let id = note.id.clone();
    // A failed attempt shows above the Summary the Note still has, if any. A Transcript no job
    // took, as one older than a remote Summary Model, waits for the user to ask.
    let offer = match summarization.failed.get(&note.id) {
        Some(failure) => {
            let provider = failure.asked;
            Some(line(
                k,
                ui,
                failure.message.clone(),
                action("Try again", RETRY_KEY, k, move |s: &mut Crumble| {
                    s.summarize(id.clone(), provider)
                }),
            ))
        }
        None if note.summary.is_none() && s.spoken() => Some(match s.summary_provider() {
            Some(provider) => line(
                k,
                ui,
                "Not summarized yet".to_owned(),
                action(
                    format!("Summarize with {}", provider.name()),
                    START_KEY,
                    k,
                    move |s: &mut Crumble| s.summarize(id.clone(), Some(provider)),
                ),
            ),
            None => line(
                k,
                ui,
                "No Summary Model picked. Choose one in Settings.".to_owned(),
                action("Open Settings", SETTINGS_KEY, k, |s: &mut Crumble| {
                    s.open_settings(SettingsTarget::Summary)
                }),
            ),
        }),
        None => None,
    };
    let summary = note.summary.as_ref().map(|summary| {
        let who = Provider::from_id(&summary.provider)
            .map_or(summary.provider.clone(), |provider| {
                provider.name().to_owned()
            });
        col()
            .gap(12.0)
            .child(
                Markdown::new(summary.text.clone())
                    .selectable(true)
                    .on_link_tx(|_: &mut Crumble, url: &str, tx: &mut rune::Tx| {
                        if let Err(error) = tx.open_url(url) {
                            eprintln!("Could not open a link of the Summary: {error}");
                        }
                    })
                    .build(k)
                    .key(TEXT_KEY),
            )
            .child(
                text(format!("Summarized by {who} · {}", summary.model))
                    .key(BY_KEY)
                    .font(k.ty.text_xsmall)
                    .color(ui.muted),
            )
    });
    body.children(offer).children(summary)
}
