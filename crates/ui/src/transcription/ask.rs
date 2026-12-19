//! The questions around a Transcript: whether to send Recordings to a remote Model (ADR 0008),
//! and whether a new Transcript may replace the Note's current one.

use super::consent::Consent;
use crate::crumble::Crumble;
use crate::shell::OpenDialog;
use crumble_notes::NoteId;
use crumble_remote::Provider;
use crumble_theme::{Surfaces, kit};
use rune::{El, row};
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog};

/// Key of the question sending audio asks.
pub(crate) const CONSENT_KEY: &str = "consent-dialog";
pub(crate) const CONSENT_SEND_KEY: &str = "consent-send";
pub(crate) const CONSENT_CANCEL_KEY: &str = "consent-dont-send";
/// Key of the question Transcribe again with… asks.
pub(crate) const REPLACE_KEY: &str = "transcribe-again-dialog";
pub(crate) const REPLACE_CONFIRM_KEY: &str = "transcribe-again-confirm";
pub(crate) const REPLACE_CANCEL_KEY: &str = "transcribe-again-cancel";

/// The Recordings waiting for the user's answer, and what they would be sent to.
pub(crate) struct ConsentAsk {
    pub(crate) ids: Vec<NoteId>,
    pub(crate) consent: Consent,
}

/// The Note whose Transcript the user is asked to replace, and with whom.
pub(crate) struct ReplaceAsk {
    pub(crate) note: NoteId,
    pub(crate) provider: Provider,
}

impl Crumble {
    /// Asks whether to send the Recordings of the Notes `ids` to `consent`'s Model. Send
    /// remembers the answer and transcribes them; Don't send leaves them untranscribed, with
    /// their Transcript tabs offering to transcribe them.
    pub(super) fn ask_consent(&mut self, ids: Vec<NoteId>, consent: Consent) {
        self.shell.dialog = Some(OpenDialog::Consent(ConsentAsk { ids, consent }));
    }

    /// Send: remembers the Model and host, and transcribes what the question was about.
    fn send_consented(&mut self) {
        let Some(OpenDialog::Consent(ask)) = self.shell.dialog.take() else {
            return;
        };
        let Consent {
            provider,
            model,
            host,
        } = ask.consent;
        self.store.add_audio_consent(provider.id(), &model, &host);
        for id in ask.ids {
            self.queue_transcription(id, provider);
        }
    }

    /// Transcribe again with `provider`: asks first when the Note has a Transcript, as the new
    /// one replaces it, then for consent when needed.
    pub(crate) fn transcribe_again(&mut self, id: NoteId, provider: Provider) {
        let replaces = self
            .note
            .shown_note()
            .is_some_and(|note| note.id == id && note.transcript.is_some());
        if replaces {
            self.shell.menu = None;
            self.shell.dialog = Some(OpenDialog::TranscribeAgain(ReplaceAsk {
                note: id,
                provider,
            }));
        } else {
            self.transcribe(id, Some(provider), true);
        }
    }

    /// Transcribe, after the replace question: closes it first, so the consent question can open
    /// in its place.
    fn confirm_replace(&mut self) {
        if let Some(OpenDialog::TranscribeAgain(ask)) = self.shell.dialog.take() {
            self.transcribe(ask.note, Some(ask.provider), true);
        }
    }
}

/// The questions about Transcripts, in the overlay `layer`, while open.
pub(crate) fn overlays(s: &Crumble, ui: &Surfaces, layer: &mut Vec<El>) {
    let k = kit(ui.dark);
    let cancel = |key: &'static str, label: &'static str| {
        Button::new(label)
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .on_press(|s: &mut Crumble| s.shell.dialog = None)
            .build(k)
            .key(key)
    };
    match &s.shell.dialog {
        Some(OpenDialog::Consent(ask)) => {
            let Consent {
                provider,
                model,
                host,
            } = &ask.consent;
            let (title, these) = match ask.ids.len() {
                1 => (
                    format!("Send this Recording to {}?", provider.name()),
                    "this Recording".to_owned(),
                ),
                count => (
                    format!("Send {count} Recordings to {}?", provider.name()),
                    format!("these {count} Recordings"),
                ),
            };
            let what = if ask.ids.len() == 1 {
                "its Transcript"
            } else {
                "their Transcripts"
            };
            let send = Button::new("Send")
                .variant(ButtonVariant::Submit)
                .control_size(ControlSize::Small)
                .on_press(Crumble::send_consented)
                .build(k)
                .key(CONSENT_SEND_KEY);
            Dialog::alert(CONSENT_KEY, title)
                .description(format!(
                    "Crumble will upload the audio of {these} to {host} to make {what}. \
                     You'll only be asked once for {model} on {host}."
                ))
                .fit()
                .close_button(false)
                .footer(
                    row()
                        .gap(8.0)
                        .justify_end()
                        .child(cancel(CONSENT_CANCEL_KEY, "Don't send"))
                        .child(send),
                )
                .open(true)
                .on_close(|s: &mut Crumble| s.shell.dialog = None)
                .build(k, layer);
        }
        Some(OpenDialog::TranscribeAgain(_)) => {
            let confirm = Button::new("Transcribe")
                .variant(ButtonVariant::Submit)
                .control_size(ControlSize::Small)
                .on_press(Crumble::confirm_replace)
                .build(k)
                .key(REPLACE_CONFIRM_KEY);
            Dialog::alert(REPLACE_KEY, "Transcribe this recording again?")
                .description("The new Transcript replaces the current one.")
                .fit()
                .close_button(false)
                .footer(
                    row()
                        .gap(8.0)
                        .justify_end()
                        .child(cancel(REPLACE_CANCEL_KEY, "Cancel"))
                        .child(confirm),
                )
                .open(true)
                .on_close(|s: &mut Crumble| s.shell.dialog = None)
                .build(k, layer);
        }
        _ => {}
    }
}
