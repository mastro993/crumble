//! Each Provider's logo, from `assets/lobehub/`: on a small rounded tile in the Providers list,
//! so names beside logos of any shape line up, and alone before its name in a Provider select's
//! row. A mono logo is tinted with the text ink, as the app's icons are; a color one keeps its
//! colors. The OpenAI-compatible server, which stands for any server, and Local Models, which
//! Crumble runs, have one of the app's icons instead.

use crumble_remote::Provider;
use crumble_theme::Surfaces;
use rune::{El, Icon, el, icon};

/// Side of the tile a logo sits on.
const TILE_SIZE: f32 = 28.0;
/// Corner radius of the tile.
const TILE_RADIUS: f32 = 7.0;
/// Side of the logo on its tile.
const LOGO_SIZE: f32 = 20.0;

macro_rules! logos {
    ($($name:ident = $dir:literal / $file:literal),* $(,)?) => {
        $(static $name: Icon = Icon::svg(
            stringify!($name),
            include_str!(concat!("../../../../assets/", $dir, "/", $file)),
        );)*
    };
}

logos! {
    APPLE = "lobehub" / "apple.svg",
    ANTHROPIC = "lobehub" / "anthropic.svg",
    OPENAI = "lobehub" / "openai.svg",
    GEMINI = "lobehub" / "gemini.svg",
    ELEVENLABS = "lobehub" / "elevenlabs.svg",
    OPENROUTER = "lobehub" / "openrouter.svg",
    DEEPSEEK = "lobehub" / "deepseek.svg",
    XAI = "lobehub" / "xai.svg",
    // Crumble's own icons for what has no logo: any server, and the Local Models section's chip.
    GLOBE = "hugeicons" / "Globe02Icon.svg",
    CHIP = "hugeicons" / "CpuIcon.svg",
}

/// `provider`'s logo: its own colors when the file names them, else tinted by the ink given.
fn logo(provider: Provider) -> &'static Icon {
    match provider {
        Provider::Apple => &APPLE,
        Provider::Anthropic => &ANTHROPIC,
        Provider::OpenAi => &OPENAI,
        Provider::Gemini => &GEMINI,
        Provider::ElevenLabs => &ELEVENLABS,
        Provider::OpenRouter => &OPENROUTER,
        Provider::DeepSeek => &DEEPSEEK,
        Provider::Xai => &XAI,
        Provider::OpenAiCompatible => &GLOBE,
        // The icon of the Local Models section.
        Provider::Local => &CHIP,
    }
}

/// `provider`'s logo alone, `size` wide, as a menu row leads with an icon.
pub(crate) fn mark(provider: Provider, size: f32, ink: rune::Color) -> El {
    icon(logo(provider), size).color(ink)
}

/// `provider`'s logo on its tile.
pub(crate) fn tile(ui: &Surfaces, provider: Provider) -> El {
    el().key(format!("provider-logo-{}", provider.id()))
        .size(TILE_SIZE, TILE_SIZE)
        .shrink_by(0.0)
        .center()
        .radius(TILE_RADIUS)
        .border(1.0, ui.edge)
        .fill(ui.page)
        .child(mark(provider, LOGO_SIZE, ui.ink))
}

#[cfg(test)]
mod tests {
    use super::logo;
    use crumble_remote::Provider;

    #[test]
    fn every_provider_has_its_own_logo() {
        let mut seen = Vec::new();
        for provider in Provider::ALL {
            let icon = logo(provider);
            assert!(!seen.contains(&std::ptr::from_ref(icon)), "{provider:?}");
            seen.push(std::ptr::from_ref(icon));
        }
        assert_eq!(seen.len(), Provider::ALL.len());
    }
}
