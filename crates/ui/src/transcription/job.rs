//! A transcription job's work, which runs on Rune's task pool: getting Apple's speech model for
//! the locale when this Mac lacks it, then transcribing the Recording's tracks.

use super::{Failure, Stage};
use crate::engines::Engines;
use crumble_remote::Provider;
use crumble_transcribe::{ModelStatus, Segment, Transcriber};
use std::path::Path;

/// What a finished job made: the Model that made it and its segments, or why it failed.
pub(crate) struct Made {
    pub(crate) provider: Provider,
    pub(crate) model: String,
    pub(crate) locale: String,
    pub(crate) result: Result<Vec<Segment>, Failure>,
}

impl Engines {
    /// Makes the Transcript of the Recording in `dir` with `transcriber`, in `locale`, sending
    /// each stage to `stage`. Blocks, on a task thread.
    pub(crate) fn transcribe(
        &self,
        transcriber: &dyn Transcriber,
        dir: &Path,
        locale: &str,
        stage: &mut (dyn FnMut(Stage) + Send),
    ) -> Made {
        let (provider, model) = (transcriber.provider(), transcriber.model().to_owned());
        let result = match self {
            Engines::Mac => make_transcript(transcriber, dir, locale, stage),
            Engines::Silent => Err(Failure::Transcribe {
                message: None,
                provider,
            }),
            #[cfg(test)]
            Engines::Scripted(script) => {
                if let Ok(mut ran) = script.transcribed.lock() {
                    ran.push(crate::engines::script::Ran {
                        provider,
                        model: model.clone(),
                    });
                }
                stage(Stage::Transcribing(0.5));
                script.pass();
                script
                    .transcripts
                    .lock()
                    .ok()
                    .and_then(|mut next| next.pop_front())
                    .unwrap_or(Ok(Vec::new()))
            }
        };
        Made {
            provider,
            model,
            locale: locale.to_owned(),
            result,
        }
    }
}

/// Makes the Transcript of the Recording in `dir` with `transcriber`, getting Apple's model for
/// `locale` first if this Mac lacks it.
fn make_transcript(
    transcriber: &dyn Transcriber,
    dir: &Path,
    locale: &str,
    stage: &mut (dyn FnMut(Stage) + Send),
) -> Result<Vec<Segment>, Failure> {
    let provider = transcriber.provider();
    if provider == Provider::Apple {
        match crumble_transcribe::model_status(locale) {
            ModelStatus::Installed => {}
            ModelStatus::Unsupported => {
                return Err(Failure::Unsupported {
                    language: crumble_transcribe::language_name(locale),
                });
            }
            ModelStatus::Downloadable | ModelStatus::Downloading => {
                let language = crumble_transcribe::language_name(locale);
                crumble_transcribe::install_model(locale, |fraction| {
                    stage(Stage::Downloading {
                        language: language.clone(),
                        fraction,
                    });
                })
                .map_err(|error| {
                    eprintln!("Could not download the speech model: {error:#}");
                    Failure::Download
                })?;
            }
        }
    }
    stage(Stage::Transcribing(0.0));
    transcriber
        .transcribe(dir, locale, &mut |fraction| {
            stage(Stage::Transcribing(fraction));
        })
        .map_err(|error| {
            eprintln!("Could not transcribe the Recording: {error:#}");
            Failure::Transcribe {
                // Apple's errors are for developers; a remote Model's say what to fix.
                message: (provider != Provider::Apple).then(|| error.to_string()),
                provider,
            }
        })
}
