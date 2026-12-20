//! Warm Editorial Minimalism design tokens, WCAG AA+ swatches, and typography
//! helpers for Minimaldoro.
//!
//! Preserves Minimaldoro's vermilion (`#FA520F` -> `#FF7B00`) brand identity across
//! calibrated Light and Dark themes while guaranteeing legible ink contrast for
//! every `EventColor`, semantic status pill, and desktop widget surface.

use rune::{Color, TextStyle};
use rune_kit::{Kit, PaletteFocus, PaletteSeed};

use crate::domain::{EventColor, WidgetStyle};

/// Per-event semantic color tokens derived for the active light or dark surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwatchTokens {
    /// Vivid indicator dot used in color pickers and compact markers.
    pub dot: Color,
    /// WCAG AA+ legible foreground ink for numerals, badges, and accented copy.
    pub ink: Color,
    /// Subtle tinted surface for pills, tags, and highlighted icon wells.
    pub soft_bg: Color,
    /// Subtle tinted border pairing with `soft_bg`.
    pub soft_border: Color,
    /// Accent strip drawn along card or widget edges.
    pub strip: Color,
}

/// Complete semantic color palette for Minimaldoro's Light and Dark themes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiTheme {
    pub dark: bool,
    pub canvas: Color,
    pub chrome_bg: Color,
    pub surface: Color,
    pub surface_elevated: Color,
    pub surface_muted: Color,
    pub surface_hover: Color,
    pub border: Color,
    pub border_strong: Color,
    pub divider: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_end: Color,
    pub accent_soft: Color,
    pub accent_border: Color,
    pub urgent_bg: Color,
    pub urgent_border: Color,
    pub urgent_ink: Color,
    pub today_bg: Color,
    pub today_border: Color,
    pub today_ink: Color,
    pub celebrated_bg: Color,
    pub celebrated_border: Color,
    pub celebrated_ink: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub danger_border: Color,
    pub scrim: Color,
    pub toast_bg: Color,
    pub toast_text: Color,
    pub shadow_card: Color,
    pub shadow_modal: Color,
}

impl UiTheme {
    /// Builds the Minimaldoro theme for light (`dark == false`) or dark (`dark == true`).
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                canvas: Color::srgb(0x101013),
                chrome_bg: Color::srgb(0x141418),
                surface: Color::srgb(0x18181D),
                surface_elevated: Color::srgb(0x212128),
                surface_muted: Color::srgb(0x141418),
                surface_hover: Color::srgb(0x272730),
                border: Color::srgb(0x2A2A34),
                border_strong: Color::srgb(0x3A3A47),
                divider: Color::srgb(0x23232C),
                text: Color::srgb(0xF4F4F5),
                text_secondary: Color::srgb(0xA1A1AA),
                text_muted: Color::srgb(0x878794),
                accent: Color::srgb(0xFF6A2B),
                accent_end: Color::srgb(0xFF9233),
                accent_soft: Color::srgb(0xFF6A2B).alpha(0.14),
                accent_border: Color::srgb(0xFF6A2B).alpha(0.36),
                urgent_bg: Color::srgb(0xF59E0B).alpha(0.14),
                urgent_border: Color::srgb(0xFBBF24).alpha(0.32),
                urgent_ink: Color::srgb(0xFCD34D),
                today_bg: Color::srgb(0xFF6A2B).alpha(0.14),
                today_border: Color::srgb(0xFF6A2B).alpha(0.36),
                today_ink: Color::srgb(0xFF9461),
                celebrated_bg: Color::srgb(0x10B981).alpha(0.14),
                celebrated_border: Color::srgb(0x34D399).alpha(0.32),
                celebrated_ink: Color::srgb(0x6EE7B7),
                danger: Color::srgb(0xF87171),
                danger_soft: Color::srgb(0xEF4444).alpha(0.14),
                danger_border: Color::srgb(0xF87171).alpha(0.34),
                scrim: Color::srgba(0x0000009E),
                toast_bg: Color::srgb(0xF4F4F5),
                toast_text: Color::srgb(0x141418),
                shadow_card: Color::srgba(0x00000059),
                shadow_modal: Color::srgba(0x0000008C),
            }
        } else {
            Self {
                dark: false,
                canvas: Color::srgb(0xF6F5F2),
                chrome_bg: Color::srgb(0xF9F8F5),
                surface: Color::srgb(0xFFFFFF),
                surface_elevated: Color::srgb(0xFAF9F7),
                surface_muted: Color::srgb(0xF4F3F0),
                surface_hover: Color::srgb(0xF0EEE9),
                border: Color::srgb(0xE5E2DC),
                border_strong: Color::srgb(0xD4CFC7),
                divider: Color::srgb(0xECEAE4),
                text: Color::srgb(0x18181B),
                text_secondary: Color::srgb(0x52525B),
                text_muted: Color::srgb(0x6B6B74),
                accent: Color::srgb(0xFA520F),
                accent_end: Color::srgb(0xFF7B00),
                accent_soft: Color::srgb(0xFA520F).alpha(0.10),
                accent_border: Color::srgb(0xFA520F).alpha(0.28),
                urgent_bg: Color::srgb(0xF59E0B).alpha(0.11),
                urgent_border: Color::srgb(0xD97706).alpha(0.28),
                urgent_ink: Color::srgb(0xB45309),
                today_bg: Color::srgb(0xFA520F).alpha(0.10),
                today_border: Color::srgb(0xFA520F).alpha(0.28),
                today_ink: Color::srgb(0xC83705),
                celebrated_bg: Color::srgb(0x10B981).alpha(0.10),
                celebrated_border: Color::srgb(0x059669).alpha(0.28),
                celebrated_ink: Color::srgb(0x047857),
                danger: Color::srgb(0xC81E1E),
                danger_soft: Color::srgb(0xDC2626).alpha(0.10),
                danger_border: Color::srgb(0xDC2626).alpha(0.28),
                scrim: Color::srgba(0x14141866),
                toast_bg: Color::srgb(0x18181B),
                toast_text: Color::srgb(0xFAFAFA),
                shadow_card: Color::srgba(0x18181B12),
                shadow_modal: Color::srgba(0x18181B2E),
            }
        }
    }

    /// Returns hand-tuned, WCAG AA+ verified tokens for each `EventColor` in
    /// both Light and Dark appearances.
    pub fn swatch(&self, color: EventColor) -> SwatchTokens {
        if self.dark {
            match color {
                EventColor::Amber => SwatchTokens {
                    dot: Color::srgb(0xFBBF24),
                    ink: Color::srgb(0xFCD34D),
                    soft_bg: Color::srgb(0xF59E0B).alpha(0.14),
                    soft_border: Color::srgb(0xFBBF24).alpha(0.32),
                    strip: Color::srgb(0xFBBF24),
                },
                EventColor::Tangerine => SwatchTokens {
                    dot: Color::srgb(0xFB923C),
                    ink: Color::srgb(0xFDBA74),
                    soft_bg: Color::srgb(0xFB923C).alpha(0.14),
                    soft_border: Color::srgb(0xFB923C).alpha(0.32),
                    strip: Color::srgb(0xFB923C),
                },
                EventColor::Vermilion => SwatchTokens {
                    dot: Color::srgb(0xFF6A2B),
                    ink: Color::srgb(0xFF9461),
                    soft_bg: Color::srgb(0xFF6A2B).alpha(0.14),
                    soft_border: Color::srgb(0xFF6A2B).alpha(0.34),
                    strip: Color::srgb(0xFF6A2B),
                },
                EventColor::Coral => SwatchTokens {
                    dot: Color::srgb(0xFB7185),
                    ink: Color::srgb(0xFDA4AF),
                    soft_bg: Color::srgb(0xFB7185).alpha(0.14),
                    soft_border: Color::srgb(0xFB7185).alpha(0.32),
                    strip: Color::srgb(0xFB7185),
                },
                EventColor::Violet => SwatchTokens {
                    dot: Color::srgb(0xA78BFA),
                    ink: Color::srgb(0xC4B5FD),
                    soft_bg: Color::srgb(0xA78BFA).alpha(0.14),
                    soft_border: Color::srgb(0xA78BFA).alpha(0.32),
                    strip: Color::srgb(0xA78BFA),
                },
                EventColor::Cobalt => SwatchTokens {
                    dot: Color::srgb(0x60A5FA),
                    ink: Color::srgb(0x93C5FD),
                    soft_bg: Color::srgb(0x60A5FA).alpha(0.14),
                    soft_border: Color::srgb(0x60A5FA).alpha(0.32),
                    strip: Color::srgb(0x60A5FA),
                },
                EventColor::Emerald => SwatchTokens {
                    dot: Color::srgb(0x34D399),
                    ink: Color::srgb(0x6EE7B7),
                    soft_bg: Color::srgb(0x34D399).alpha(0.14),
                    soft_border: Color::srgb(0x34D399).alpha(0.32),
                    strip: Color::srgb(0x34D399),
                },
                EventColor::Slate => SwatchTokens {
                    dot: Color::srgb(0x94A3B8),
                    ink: Color::srgb(0xCBD5E1),
                    soft_bg: Color::srgb(0x94A3B8).alpha(0.14),
                    soft_border: Color::srgb(0x94A3B8).alpha(0.32),
                    strip: Color::srgb(0x94A3B8),
                },
            }
        } else {
            match color {
                EventColor::Amber => SwatchTokens {
                    dot: Color::srgb(0xFFB83E),
                    ink: Color::srgb(0xB45309),
                    soft_bg: Color::srgb(0xFFB83E).alpha(0.11),
                    soft_border: Color::srgb(0xD97706).alpha(0.28),
                    strip: Color::srgb(0xF59E0B),
                },
                EventColor::Tangerine => SwatchTokens {
                    dot: Color::srgb(0xFB923C),
                    ink: Color::srgb(0xC2410C),
                    soft_bg: Color::srgb(0xF97316).alpha(0.11),
                    soft_border: Color::srgb(0xEA580C).alpha(0.28),
                    strip: Color::srgb(0xF97316),
                },
                EventColor::Vermilion => SwatchTokens {
                    dot: Color::srgb(0xFA520F),
                    ink: Color::srgb(0xC83705),
                    soft_bg: Color::srgb(0xFA520F).alpha(0.10),
                    soft_border: Color::srgb(0xFA520F).alpha(0.28),
                    strip: Color::srgb(0xFA520F),
                },
                EventColor::Coral => SwatchTokens {
                    dot: Color::srgb(0xF43F5E),
                    ink: Color::srgb(0xBE123C),
                    soft_bg: Color::srgb(0xF43F5E).alpha(0.10),
                    soft_border: Color::srgb(0xE11D48).alpha(0.28),
                    strip: Color::srgb(0xF43F5E),
                },
                EventColor::Violet => SwatchTokens {
                    dot: Color::srgb(0x8B5CF6),
                    ink: Color::srgb(0x6D28D9),
                    soft_bg: Color::srgb(0x8B5CF6).alpha(0.10),
                    soft_border: Color::srgb(0x7C3AED).alpha(0.28),
                    strip: Color::srgb(0x8B5CF6),
                },
                EventColor::Cobalt => SwatchTokens {
                    dot: Color::srgb(0x2563EB),
                    ink: Color::srgb(0x1D4ED8),
                    soft_bg: Color::srgb(0x2563EB).alpha(0.10),
                    soft_border: Color::srgb(0x2563EB).alpha(0.28),
                    strip: Color::srgb(0x2563EB),
                },
                EventColor::Emerald => SwatchTokens {
                    dot: Color::srgb(0x10B981),
                    ink: Color::srgb(0x047857),
                    soft_bg: Color::srgb(0x10B981).alpha(0.10),
                    soft_border: Color::srgb(0x059669).alpha(0.28),
                    strip: Color::srgb(0x10B981),
                },
                EventColor::Slate => SwatchTokens {
                    dot: Color::srgb(0x64748B),
                    ink: Color::srgb(0x475569),
                    soft_bg: Color::srgb(0x64748B).alpha(0.10),
                    soft_border: Color::srgb(0x475569).alpha(0.26),
                    strip: Color::srgb(0x64748B),
                },
            }
        }
    }

    /// Derives a synchronized `rune_kit::Kit` with accent-colored focus rings.
    pub fn kit(&self) -> Kit {
        Kit::from_palette_focus(
            PaletteSeed {
                bg: self.canvas,
                fg: self.text,
                accent: self.accent,
            },
            PaletteFocus::Accent,
        )
    }

    /// Computes the background fill for a desktop widget window given its style
    /// and user-configured opacity (`0.0..=1.0`).
    pub fn widget_surface(&self, style: WidgetStyle, opacity: f32) -> Color {
        let clamped = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        match style {
            WidgetStyle::Solid => self.surface.alpha(clamped),
            WidgetStyle::Glass => {
                if self.dark {
                    Color::srgb(0x18181E).alpha(clamped * 0.70)
                } else {
                    Color::srgb(0xFAF9F6).alpha(clamped * 0.74)
                }
            }
            WidgetStyle::Minimal => {
                if self.dark {
                    Color::srgb(0x101014).alpha(clamped * 0.26)
                } else {
                    Color::srgb(0xFFFFFF).alpha(clamped * 0.18)
                }
            }
        }
    }
}

/// Computes the WCAG 2.1 contrast ratio (`1.0..=21.0`) between two opaque colors.
pub fn contrast_ratio(a: Color, b: Color) -> f32 {
    let la = a.luminance();
    let lb = b.luminance();
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Large hero countdown numeral with tight display tracking and tabular figures.
pub const fn font_hero_numeral(size: f32) -> TextStyle {
    TextStyle::new(size, 700.0)
        .lh(size * 1.02)
        .tracking(-size * 0.04)
        .features("'tnum' 1")
}

/// Primary event-card countdown numeral (`44 pt`, bold, tabular figures).
pub const fn font_card_numeral() -> TextStyle {
    TextStyle::new(44.0, 700.0)
        .lh(44.0 * 1.02)
        .tracking(-44.0 * 0.035)
        .features("'tnum' 1")
}

/// Application header title (`15 pt`, bold).
pub const fn font_app_title() -> TextStyle {
    TextStyle::new(15.0, 700.0).lh(20.0).tracking(-0.2)
}

/// Modal dialog heading (`18 pt`, semibold-bold).
pub const fn font_modal_title() -> TextStyle {
    TextStyle::new(18.0, 650.0).lh(24.0).tracking(-0.25)
}

/// Event card title (`14.5 pt`, semibold).
pub const fn font_card_title() -> TextStyle {
    TextStyle::new(14.5, 600.0).lh(20.0).tracking(-0.1)
}

/// Standard body copy (`13.5 pt`, regular, `19.5 pt` leading).
pub const fn font_body() -> TextStyle {
    TextStyle::new(13.5, 400.0).lh(19.5)
}

/// Emphasized body copy (`13.5 pt`, medium).
pub const fn font_body_medium() -> TextStyle {
    TextStyle::new(13.5, 550.0).lh(19.5)
}

/// Form field and button label (`12.5 pt`, semibold).
pub const fn font_label() -> TextStyle {
    TextStyle::new(12.5, 600.0).lh(17.0)
}

/// Secondary caption and metadata (`11.5 pt`, medium).
pub const fn font_caption() -> TextStyle {
    TextStyle::new(11.5, 500.0).lh(15.5)
}

/// Compact uppercase section/badge micro-label (`10.5 pt`, semibold, wide tracking).
pub const fn font_micro() -> TextStyle {
    TextStyle::new(10.5, 600.0).lh(14.0).tracking(0.4)
}

/// Monospace tabular numeral / date / shortcut style (`12.5 pt`, medium).
pub const fn font_mono() -> TextStyle {
    TextStyle::new(12.5, 500.0)
        .lh(17.5)
        .mono()
        .features("'tnum' 1")
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_SWATCHES: [(&str, EventColor); 8] = [
        ("Amber", EventColor::Amber),
        ("Tangerine", EventColor::Tangerine),
        ("Vermilion", EventColor::Vermilion),
        ("Coral", EventColor::Coral),
        ("Violet", EventColor::Violet),
        ("Cobalt", EventColor::Cobalt),
        ("Emerald", EventColor::Emerald),
        ("Slate", EventColor::Slate),
    ];

    fn composite_over(fg: Color, bg: Color) -> Color {
        let a = fg.a.clamp(0.0, 1.0);
        let inv = 1.0 - a;
        Color {
            r: fg.r * a + bg.r * inv,
            g: fg.g * a + bg.g * inv,
            b: fg.b * a + bg.b * inv,
            a: 1.0,
        }
    }

    #[test]
    fn all_event_swatch_inks_pass_wcag_aa_on_surface_in_light_and_dark() {
        for (mode_name, dark) in [("light", false), ("dark", true)] {
            let theme = UiTheme::new(dark);
            for (color_name, event_color) in ALL_SWATCHES {
                let swatch = theme.swatch(event_color);
                let ratio = contrast_ratio(swatch.ink, theme.surface);
                assert!(
                    ratio >= 4.5,
                    "{mode_name} swatch {color_name} ink contrast on surface was {ratio:.2}:1 (expected >= 4.5:1)"
                );
            }
        }
    }

    #[test]
    fn all_event_swatch_inks_pass_wcag_aa_on_soft_bg_in_light_and_dark() {
        for (mode_name, dark) in [("light", false), ("dark", true)] {
            let theme = UiTheme::new(dark);
            for (color_name, event_color) in ALL_SWATCHES {
                let swatch = theme.swatch(event_color);
                let pill_bg = composite_over(swatch.soft_bg, theme.surface);
                let ratio = contrast_ratio(swatch.ink, pill_bg);
                assert!(
                    ratio >= 4.5,
                    "{mode_name} swatch {color_name} ink contrast on soft_bg was {ratio:.2}:1 (expected >= 4.5:1)"
                );
            }
        }
    }

    #[test]
    fn text_and_semantic_status_tokens_pass_wcag_aa() {
        for (mode_name, dark) in [("light", false), ("dark", true)] {
            let theme = UiTheme::new(dark);

            for (label, fg, bg) in [
                ("text/surface", theme.text, theme.surface),
                ("text/canvas", theme.text, theme.canvas),
                (
                    "text_secondary/surface",
                    theme.text_secondary,
                    theme.surface,
                ),
                ("text_secondary/canvas", theme.text_secondary, theme.canvas),
                ("text_muted/surface", theme.text_muted, theme.surface),
                ("text_muted/canvas", theme.text_muted, theme.canvas),
                ("urgent_ink/surface", theme.urgent_ink, theme.surface),
                (
                    "urgent_ink/urgent_bg",
                    theme.urgent_ink,
                    composite_over(theme.urgent_bg, theme.surface),
                ),
                ("today_ink/surface", theme.today_ink, theme.surface),
                (
                    "today_ink/today_bg",
                    theme.today_ink,
                    composite_over(theme.today_bg, theme.surface),
                ),
                (
                    "celebrated_ink/surface",
                    theme.celebrated_ink,
                    theme.surface,
                ),
                (
                    "celebrated_ink/celebrated_bg",
                    theme.celebrated_ink,
                    composite_over(theme.celebrated_bg, theme.surface),
                ),
                ("danger/surface", theme.danger, theme.surface),
                ("toast_text/toast_bg", theme.toast_text, theme.toast_bg),
            ] {
                let ratio = contrast_ratio(fg, bg);
                assert!(
                    ratio >= 4.5,
                    "{mode_name} {label} contrast was {ratio:.2}:1 (expected >= 4.5:1)"
                );
            }
        }
    }

    #[test]
    fn widget_surface_styles_and_opacity_clamping_work_in_both_themes() {
        for dark in [false, true] {
            let theme = UiTheme::new(dark);
            let solid = theme.widget_surface(WidgetStyle::Solid, 1.0);
            let glass = theme.widget_surface(WidgetStyle::Glass, 1.0);
            let minimal = theme.widget_surface(WidgetStyle::Minimal, 1.0);

            assert!((solid.a - 1.0).abs() < 1e-6);
            assert!(glass.a > minimal.a && glass.a < solid.a);
            assert!(minimal.a > 0.0);

            // Clamping and non-finite guards
            assert_eq!(theme.widget_surface(WidgetStyle::Solid, -0.5).a, 0.0);
            assert_eq!(theme.widget_surface(WidgetStyle::Solid, 2.5).a, 1.0);
            assert_eq!(theme.widget_surface(WidgetStyle::Solid, f32::NAN).a, 1.0);
        }
    }

    #[test]
    fn kit_and_typography_helpers_match_design_contract() {
        let light_kit = UiTheme::new(false).kit();
        let dark_kit = UiTheme::new(true).kit();
        assert_ne!(light_kit.c.bg_base, dark_kit.c.bg_base);

        let hero = font_hero_numeral(64.0);
        assert_eq!(hero.size, 64.0);
        assert_eq!(hero.weight, 700.0);
        assert_eq!(hero.features, "'tnum' 1");

        let card = font_card_numeral();
        assert_eq!(card.size, 44.0);
        assert_eq!(card.weight, 700.0);
        assert_eq!(card.features, "'tnum' 1");

        let mono = font_mono();
        assert_eq!(mono.features, "'tnum' 1");
    }
}
