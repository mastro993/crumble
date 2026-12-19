//! Crumble's colors and dimensions, and the rune-kit [`Kit`] built from them (ADR 0012).

use rune::{Color, Shadow, TextStyle};
use rune_kit::{Kit, MenuMetrics, PaletteFocus, PaletteSeed};
use std::sync::OnceLock;

/// Height of the window header row.
pub const HEADER_HEIGHT: f32 = 42.0;

/// Horizontal padding of the main column, shared by the header and the page so their
/// edges line up.
pub const CONTENT_PADDING: f32 = 24.0;

/// A page's title, as on the pages that show only their title: 20 pt on a 28 pt line.
pub const PAGE_TITLE: TextStyle = TextStyle::new(20.0, 400.0).lh(28.0);

/// Corner radius of large content surfaces such as the Calendar grids and the page panel.
pub const SURFACE_RADIUS: f32 = 12.0;

/// Space between the page panel and the window's trailing and bottom edges, so the panel's
/// corners sit concentric inside the window's.
pub const PANEL_INSET: f32 = 4.0;

/// Rail metrics in points: the icon column always on the window's leading edge.
pub mod rail {
    /// Width of the rail.
    pub const WIDTH: f32 = 52.0;
    /// Side of a rail button, centred in the rail.
    pub const BUTTON_SIZE: f32 = 36.0;
    /// Corner radius of a rail button's fill.
    pub const RADIUS: f32 = 10.0;
    /// Rail button icon size.
    pub const ICON_SIZE: f32 = 20.0;
    /// Space between rail buttons, and above the first and below the last.
    pub const GAP: f32 = 8.0;
}

/// How much of the shell color a second-level column takes on over the page.
const COLUMN_SHELL_SHARE: f32 = 0.35;

/// Sidebar metrics in points, shared by the Agenda list and the Settings sections.
pub mod sidebar {
    /// Width a sidebar starts at.
    pub const DEFAULT_WIDTH: f32 = 320.0;
    /// Narrowest a sidebar resizes to.
    pub const MIN_WIDTH: f32 = 240.0;
    /// Widest a sidebar resizes to.
    pub const MAX_WIDTH: f32 = 480.0;
    /// Seconds a sidebar takes to slide open or shut.
    pub const SLIDE_SECONDS: f32 = 0.22;
    /// Width of the grip along a sidebar's trailing edge.
    pub const GRIP_WIDTH: f32 = 6.0;
    /// Width of the line that marks the edge while it is held, centred on the hairline.
    pub const HIGHLIGHT_WIDTH: f32 = 3.0;
    /// Points an arrow key resizes by.
    pub const KEY_STEP: f32 = 8.0;
    /// Horizontal padding inside a row.
    pub const ROW_PADDING: f32 = 8.0;
    /// Corner radius of a row's selection fill.
    pub const RADIUS: f32 = 8.0;
}

/// The page panel's shadow over the header and rail: a soft wide blur and a tighter one
/// beneath it, so the panel reads as raised above the chrome.
pub fn panel_shadow() -> [Shadow; 2] {
    let ink = |alpha| Color::BLACK.alpha(alpha);
    [
        Shadow {
            x: 0.0,
            y: 1.0,
            blur: 8.0,
            spread: 0.0,
            color: ink(0.04),
            inset: false,
        },
        Shadow {
            x: 0.0,
            y: 0.0,
            blur: 2.0,
            spread: 0.0,
            color: ink(0.03),
            inset: false,
        },
    ]
}

/// The warm palette's named surfaces and inks for one appearance: cream surfaces and brown ink.
/// Light mode lightens in steps from the shell behind the header and rail, through a
/// second-level column, to the page, with cards a hair above it. Dark mode puts cream ink on
/// warm charcoals, stepping up from the page through cards to the shell, with one fill above
/// them for rows, selections and borders.
#[derive(Clone, Copy, Debug)]
pub struct Surfaces {
    /// Behind the header and rail, and the sidebar color.
    pub shell: Color,
    /// The page panel.
    pub page: Color,
    /// Cards inside pages, such as the Note card and the Year view's months.
    pub card: Color,
    /// Fills of buttons, selections and weekend shading.
    pub fill: Color,
    /// A selected sidebar row's fill, a step below its column.
    pub row_fill: Color,
    /// Primary text and icons.
    pub ink: Color,
    /// The accent: buttons, the selected rail icon, today's circle.
    pub primary: Color,
    /// Secondary text and icons, the second ink at 72% in light mode and 83% in dark mode.
    pub muted: Color,
    /// The edge of cards, panels and controls: the ink at 6% (7% in dark mode).
    pub edge: Color,
    /// The current time line and its label.
    pub danger: Color,
    /// Dark mode.
    pub dark: bool,
}

impl Surfaces {
    /// Unselected rail icons and hints: 76% of the secondary ink.
    pub fn faint(&self) -> Color {
        self.muted.alpha(self.muted.a * 0.76)
    }

    /// The line between a card's rows: the ink at 6% (8% in dark mode), as faint as the card's
    /// edge, so the card still reads as one piece.
    pub fn divider(&self) -> Color {
        self.ink.alpha(if self.dark { 0.08 } else { 0.06 })
    }

    /// A second-level column, such as the Agenda list and the Settings sidebar: the shell color
    /// over the page at 35%, so the column sits between them, nearer the page.
    pub fn column(&self) -> Color {
        self.page.mix(self.shell, COLUMN_SHELL_SHARE)
    }
}

/// The surfaces of one appearance.
pub fn surfaces(dark: bool) -> &'static Surfaces {
    static SURFACES: [OnceLock<Surfaces>; 2] = [OnceLock::new(), OnceLock::new()];
    SURFACES[usize::from(dark)].get_or_init(|| palette(dark))
}

fn palette(dark: bool) -> Surfaces {
    let s = Color::srgb;
    if dark {
        let cream = s(0xfaf5ef);
        Surfaces {
            shell: s(0x221c15),
            page: s(0x0d0a07),
            card: s(0x201b15),
            fill: s(0x3a3228),
            row_fill: s(0x3a3228),
            ink: cream,
            primary: cream,
            muted: Color::srgba(0xf0e2d0d3),
            edge: Color::srgba(0xfaf5ef12),
            danger: s(0xf87171),
            dark,
        }
    } else {
        Surfaces {
            shell: s(0xf7f0e7),
            page: s(0xfefcf9),
            card: s(0xffffff),
            fill: s(0xf2e5d5),
            row_fill: s(0xf4eadd),
            ink: s(0x1f150a),
            primary: s(0x3e2b13),
            muted: Color::srgba(0x3e2b13b8),
            edge: Color::srgba(0x1f150a0f),
            danger: s(0xdc2626),
            dark,
        }
    }
}

/// The rune-kit tokens for one appearance, built once from [`surfaces`]: rune-kit derives the
/// component states from the page, ink and accent, then the fills and edges take Crumble's.
pub fn kit(dark: bool) -> &'static Kit {
    static KITS: [OnceLock<Kit>; 2] = [OnceLock::new(), OnceLock::new()];
    KITS[usize::from(dark)].get_or_init(|| build(surfaces(dark)))
}

fn build(surfaces: &Surfaces) -> Kit {
    let seed = PaletteSeed {
        bg: surfaces.page,
        fg: surfaces.ink,
        accent: surfaces.primary,
    };
    // Focus rings are the second ink, as before Rune.
    let mut kit = Kit::from_palette_focus(seed, PaletteFocus::Custom(surfaces.muted));
    let c = &mut kit.c;
    c.page = surfaces.page;
    c.layer_01 = surfaces.card;
    c.layer_02 = surfaces.shell;
    c.layer_03 = surfaces.row_fill;
    c.layer_04 = surfaces.fill;
    c.text_muted = surfaces.muted;
    c.icon_muted = surfaces.muted;
    c.border_base = surfaces.edge;
    c.border_weak = surfaces.edge;
    c.hover = surfaces.fill.alpha(0.5);
    c.pressed = surfaces.fill.alpha(0.7);
    // Cards, popovers and menus float a step above whatever they open over: white in light
    // mode, and the fill in dark mode, where the card color sits below the sidebar's.
    let float = if surfaces.dark {
        surfaces.fill
    } else {
        surfaces.card
    };
    c.surface_raised = float;
    c.surface_float = float;
    // The accent is a shade of the ink, so a switch that is on takes its knob in the page
    // color, like text on an accent button; the kit's ink knob would vanish into the track.
    c.knob_on = surfaces.page;
    // A menu takes the card color unless it is told otherwise, which in dark mode sits below
    // the popovers its row menus open from.
    kit.metrics.menu = Some(MenuMetrics {
        fill: Some(float),
        ..MenuMetrics::kit(&kit)
    });
    kit
}

#[cfg(test)]
mod tests {
    use super::{kit, surfaces};
    use rune::Color;

    /// WCAG contrast of `text` over an opaque `surface`, blended in sRGB as the window does.
    fn contrast(text: Color, surface: Color) -> f32 {
        use rune::color::{extended_srgb_decode as decode, extended_srgb_encode as encode};
        let blend = |t: f32, s: f32| decode(encode(t) * text.a + encode(s) * (1.0 - text.a));
        let blended = Color {
            r: blend(text.r, surface.r),
            g: blend(text.g, surface.g),
            b: blend(text.b, surface.b),
            a: 1.0,
        };
        let (a, b) = (blended.luminance(), surface.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn the_column_sits_between_the_shell_and_the_page_nearer_the_page() {
        for dark in [false, true] {
            let s = surfaces(dark);
            let (lo, hi) = if s.shell.luminance() < s.page.luminance() {
                (s.shell, s.page)
            } else {
                (s.page, s.shell)
            };
            let column = s.column().luminance();
            assert!(
                lo.luminance() < column && column < hi.luminance(),
                "dark={dark}"
            );
            assert!((column - s.page.luminance()).abs() < (column - s.shell.luminance()).abs());
        }
    }

    #[test]
    fn the_line_between_rows_is_as_faint_as_a_cards_edge() {
        for dark in [false, true] {
            let s = surfaces(dark);
            let line = s.divider();
            assert!(
                line.a <= 0.08,
                "dark={dark}: the ink at {:.0}%",
                line.a * 100.0
            );
            let ratio = contrast(line, s.card);
            assert!(ratio < 1.25, "dark={dark}: {ratio:.2} on the card");
        }
    }

    #[test]
    fn surfaces_keep_their_order() {
        let light = surfaces(false);
        let lightening = [
            light.fill,
            light.row_fill,
            light.shell,
            light.page,
            light.card,
        ];
        assert!(
            lightening
                .windows(2)
                .all(|pair| pair[0].luminance() < pair[1].luminance())
        );
        let dark = surfaces(true);
        let lightening = [dark.page, dark.card, dark.shell, dark.fill];
        assert!(
            lightening
                .windows(2)
                .all(|pair| pair[0].luminance() < pair[1].luminance())
        );
    }

    #[test]
    fn secondary_text_keeps_4_5_to_1_on_every_surface() {
        for dark in [false, true] {
            let s = surfaces(dark);
            for surface in [s.page, s.card, s.shell, s.row_fill, s.fill] {
                let ratio = contrast(s.muted, surface);
                assert!(ratio >= 4.5, "dark={dark}: {ratio:.2} on {surface:?}");
            }
        }
    }

    #[test]
    fn the_kit_carries_crumbles_page_and_ink() {
        for dark in [false, true] {
            let (kit, s) = (kit(dark), surfaces(dark));
            assert_eq!(kit.c.page, s.page);
            assert_eq!(kit.c.text_base, s.ink);
            assert!(std::ptr::eq(kit, super::kit(dark)), "built once per mode");
            let float = if dark { s.fill } else { s.card };
            assert_eq!(
                kit.c.surface_raised, float,
                "cards and popovers on our palette"
            );
            assert_eq!(kit.c.surface_float, float, "menus on our palette");
            let menu = kit.metrics.menu.and_then(|m| m.fill);
            assert_eq!(menu, Some(float), "context menus on our palette too");
            let knob = contrast(kit.c.knob_on, kit.c.bg_accent);
            assert!(
                knob >= 3.0,
                "dark={dark}: an on switch's knob at {knob:.2} to its track"
            );
        }
    }
}
