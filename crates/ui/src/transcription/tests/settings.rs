//! What Settings changes reach the Transcript jobs through: the address, Model and key the
//! `providers` area keeps for a Provider. Every key here is made up and kept in memory, and the
//! scripted jobs send nothing anywhere.

use super::transcribed;
use crate::engines::harness::{has, pump, recorded, script};
use crate::engines::script::Ran;
use crate::transcription::ask::CONSENT_SEND_KEY;
use crumble_remote::{Job, Listed, Provider};

/// An address off this Mac that no test reaches: the jobs here answer from a script.
const ADDRESS: &str = "https://speech.example.com/v1";

#[test]
fn a_job_reads_its_providers_address_model_and_key_from_the_providers_area() {
    let (mut runtime, id) = recorded();
    let s = &mut runtime.state;
    // As the Provider dialog and Settings › Transcription leave them.
    if let Err(error) = s.save_key(Provider::OpenAi, " sk-made-up ", Listed::default()) {
        panic!("keep the key: {error}");
    }
    s.set_provider_address(Provider::OpenAi, ADDRESS);
    s.set_provider_model(Provider::OpenAi, Job::Transcription, "whisper-made-up");
    s.store.set_transcription_provider(Provider::OpenAi.id());
    // Agreed for that Model at that host only: a job that read another address or Model would
    // ask again instead of running.
    s.store
        .add_audio_consent("openai", "whisper-made-up", "speech.example.com");
    assert_eq!(
        s.saved_key(Provider::OpenAi),
        Ok(Some("sk-made-up".to_owned())),
        "the job's key is the one the dialog kept"
    );

    s.transcribe(id.clone(), None, true);
    assert!(pump(&mut runtime, |r| !r.state.transcription.busy(&id)));
    assert!(!has(&runtime, CONSENT_SEND_KEY), "nothing to ask");
    assert_eq!(transcribed(&runtime), 1);
    let script = script(&runtime.state);
    let ran = script.transcribed.lock().map(|ran| ran.clone()).ok();
    let wanted = Ran {
        provider: Provider::OpenAi,
        model: "whisper-made-up".to_owned(),
    };
    assert_eq!(ran, Some(vec![wanted]));
}
