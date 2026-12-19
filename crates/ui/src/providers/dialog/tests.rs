//! The dialog's key flow, driven through a headless Rune runtime on fixture state, against a
//! fake server on 127.0.0.1 that logs only each request's method and path. Keys here are made
//! up, and the Keychain is the in-memory seam, so nothing reads or writes the Mac's.

mod key;
mod saved;

use crate::crumble::Crumble;
use crate::fixture;
use crate::providers::Providers;
use crate::route::Route;
use crate::settings::SettingsSection;
use crate::test_support::{Fake, now, runtime as run};
use crumble_remote::Provider;
use crumble_store::ProviderSettings;
use rune::Runtime;

/// The Provider every test sets up: a company with a key format, reached at the fake server.
const PROVIDER: Provider = Provider::Anthropic;
/// A made-up key in Anthropic's format.
pub(super) const KEY: &str = "sk-ant-api03-NOTAREALKEYNOTAREALKEY0000";

/// The Providers section on fixture state with no keys, and `PROVIDER` reached at `fake`.
pub(super) fn runtime(fake: &Fake) -> Runtime<Crumble> {
    let mut state = fixture::state(now());
    state.providers = Providers::fixture(&[]);
    let settings = ProviderSettings {
        base_url: Some(fake.address.clone()),
        ..ProviderSettings::default()
    };
    state.store.set_provider(PROVIDER.id(), settings);
    state.shell.navigate(Route::Settings);
    state.settings.section = SettingsSection::Providers;
    run(state)
}

/// Opens `PROVIDER`'s dialog by its Set up button.
pub(super) fn open_dialog(runtime: &mut Runtime<Crumble>) {
    runtime.click(&format!("settings-provider-{}-edit", PROVIDER.id()));
    runtime.frame(1.0 / 60.0);
    assert!(runtime.state.provider_dialog_open(PROVIDER));
}

/// The key `PROVIDER` has in the Keychain seam.
pub(super) fn kept(runtime: &Runtime<Crumble>) -> Option<String> {
    runtime
        .state
        .providers
        .keychain()
        .get(PROVIDER)
        .ok()
        .flatten()
}
