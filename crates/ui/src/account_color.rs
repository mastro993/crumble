//! How an Account's color is drawn: its dark or light tone, and the sRGB the custom color
//! picker holds.

use crumble_store::AccountColor;
use rune::Color;

/// How `color` is drawn in light or dark mode.
pub(crate) fn tint(color: AccountColor, dark: bool) -> Color {
    let (dark_tone, light_tone) = color.tones();
    Color::srgb(if dark { dark_tone } else { light_tone })
}

/// `0xRRGGBB` as its three 8-bit channels.
pub(crate) fn channels(srgb: u32) -> [u8; 3] {
    [(srgb >> 16) as u8, (srgb >> 8) as u8, srgb as u8]
}

/// Three 8-bit channels as `0xRRGGBB`.
pub(crate) fn pack(channels: [u8; 3]) -> u32 {
    u32::from(channels[0]) << 16 | u32::from(channels[1]) << 8 | u32::from(channels[2])
}

#[cfg(test)]
mod tests {
    use super::{channels, pack, tint};
    use crumble_store::AccountColor;
    use rune::Color;

    #[test]
    fn a_color_converts_back_to_the_srgb_it_came_from() {
        for value in [0x000000, 0xffffff, 0x3366ff, 0xdc2626, 0x0a0b0c] {
            assert_eq!(pack(channels(value)), value);
        }
    }

    #[test]
    fn a_palette_color_has_a_lighter_tone_in_dark_mode_and_a_custom_one_the_same() {
        assert_eq!(tint(AccountColor::Red, false), Color::srgb(0xdc2626));
        assert_eq!(tint(AccountColor::Red, true), Color::srgb(0xf87171));
        let custom = AccountColor::Custom(0x123456);
        assert_eq!(tint(custom, false), tint(custom, true));
    }
}
