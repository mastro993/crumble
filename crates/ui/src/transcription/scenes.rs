//! The scenes of Transcripts and Summaries: the Standup's Note with a 12:03 Recording that is
//! transcribed, summarized, or waiting for the user's answer about sending it to a remote Model.
//! The text is made up.

use crate::crumble::Crumble;
use crate::note::NoteTab;
use crate::provider_reads::ProviderReads;
use crate::scenes::{began, open_event};
use chrono::{DateTime, Utc};
use crumble_notes::{NoteId, Track, TranscriptSegment};
use crumble_remote::Provider;
use std::time::Duration;

/// The Standup, opened with a finished Recording, and its Note's id and start.
pub(crate) fn recorded(s: &mut Crumble) -> Option<(NoteId, DateTime<Utc>)> {
    let event = open_event(s, "standup")?;
    let began = began(&event)?;
    let note = s.notes.for_event(&event).ok().flatten()?;
    s.notes.set_recording_started(&note.id, began).ok()?;
    s.notes
        .finish_recording(&note.id, Duration::from_secs(12 * 60 + 3), began)
        .ok()?;
    Some((note.id, began))
}

fn line(track: Track, seconds: u64, text: &str) -> TranscriptSegment {
    TranscriptSegment {
        track,
        start: Duration::from_secs(seconds),
        end: Duration::from_secs(seconds + 6),
        text: text.to_owned(),
    }
}

/// Stores a Transcript of the Standup's Recording made by Apple's Model.
pub(crate) fn transcribed(s: &mut Crumble) -> Option<(NoteId, DateTime<Utc>)> {
    let (id, began) = recorded(s)?;
    let segments = [
        line(
            Track::System,
            4,
            "Morning everyone, let's start with the calendar redesign.",
        ),
        line(Track::Mic, 19, "I'll demo the week view today."),
        line(Track::System, 62, "Great. Then the offsite budget."),
        line(Track::Mic, 65, "Sam has the numbers."),
    ];
    s.notes
        .set_transcript(
            &id,
            "apple",
            "Apple SpeechAnalyzer",
            "en_US",
            &segments,
            began,
        )
        .ok()?;
    Some((id, began))
}

/// The Standup's Transcript tab, with four lines.
pub(crate) fn transcript(s: &mut Crumble) {
    if let Some((_, began)) = transcribed(s) {
        s.sync_note(began);
        s.note.tab = Some(NoteTab::Transcript);
    }
}

/// The Standup's Summary tab: a Summary rendered as Markdown.
pub(crate) fn summary(s: &mut Crumble) {
    let Some((id, began)) = transcribed(s) else {
        return;
    };
    let text = "## Standup\n\n- The calendar redesign ships this week.\n- Sam owns the offsite \
                budget.\n\n**Next steps**\n\n1. Demo the week view.\n2. Share the budget.";
    if s.notes
        .set_summary(&id, "apple", "Foundation Models", text, began)
        .is_ok()
    {
        s.sync_note(began);
    }
}

/// A finished Recording and a remote Transcription Model nobody agreed to send audio to yet: the
/// question is open.
pub(crate) fn consent(s: &mut Crumble) {
    let Some((id, began)) = recorded(s) else {
        return;
    };
    s.provider_reads = ProviderReads::fixture(&[Provider::OpenAi]);
    s.store.set_transcription_provider(Provider::OpenAi.id());
    s.sync_note(began);
    s.transcribe(id, None, true);
}
