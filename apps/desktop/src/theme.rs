use rune::color::hex;
use rune::Color;
use rune_kit::{Kit, PaletteFocus, PaletteSeed};

use crate::config::ThemePreference;

#[derive(Clone, Copy, Debug)]
pub struct CajueiroPalette {
    pub bg_app: Color,
    pub bg_sidebar: Color,
    pub bg_surface: Color,
    pub bg_hover: Color,
    pub bg_active: Color,
    pub bg_code: Color,
    pub bg_quote: Color,
    pub bg_error: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub text_code: Color,
    pub text_error: Color,
    pub text_on_accent: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_subtle: Color,
    pub leaf: Color,
    pub sun: Color,
    pub border_subtle: Color,
    pub border_strong: Color,
    pub danger_hover: Color,
}

fn c(value: &str) -> Color {
    hex(value).expect("valid Cajueiro hex color")
}

impl CajueiroPalette {
    /// Cajueiro Light — "Papel de Cordel & Sol"
    pub fn light() -> Self {
        Self {
            bg_app: c("#FCFBF8"),
            bg_sidebar: c("#F5F0E8"),
            bg_surface: c("#FFFFFF"),
            bg_hover: c("#ECE5DA"),
            bg_active: c("#E7DDD0"),
            bg_code: c("#F3ECE2"),
            bg_quote: c("#F8F3EB"),
            bg_error: c("#FDF2F0"),
            text_primary: c("#241D18"),
            text_secondary: c("#5E534A"),
            text_muted: c("#8F8277"),
            text_code: c("#B34220"),
            text_error: c("#B42318"),
            text_on_accent: c("#FFFFFF"),
            accent: c("#C84B28"),
            accent_hover: c("#AA3B1C"),
            accent_subtle: c("#F8E5DC"),
            leaf: c("#3B6B4C"),
            sun: c("#D4882A"),
            border_subtle: c("#E7DFD4"),
            border_strong: c("#D6CBBF"),
            danger_hover: c("#912018"),
        }
    }

    /// Cajueiro Dark — "Noite no Sertão & Castanha"
    pub fn dark() -> Self {
        Self {
            bg_app: c("#171412"),
            bg_sidebar: c("#120F0E"),
            bg_surface: c("#201C19"),
            bg_hover: c("#28231F"),
            bg_active: c("#322B26"),
            bg_code: c("#221E1B"),
            bg_quote: c("#1E1A16"),
            bg_error: c("#331A18"),
            text_primary: c("#EFEAE3"),
            text_secondary: c("#B9AEA3"),
            text_muted: c("#857A6F"),
            text_code: c("#EE8C60"),
            text_error: c("#F97066"),
            text_on_accent: c("#FFFFFF"),
            accent: c("#E87A48"),
            accent_hover: c("#F08E60"),
            accent_subtle: c("#372318"),
            leaf: c("#6AA87E"),
            sun: c("#E5A94C"),
            border_subtle: c("#2A2420"),
            border_strong: c("#3D352F"),
            danger_hover: c("#912018"),
        }
    }
}

pub fn resolve_is_dark(pref: ThemePreference, system_dark: bool) -> bool {
    match pref {
        ThemePreference::System => system_dark,
        ThemePreference::Light => false,
        ThemePreference::Dark => true,
    }
}

pub fn build_theme(is_dark: bool) -> (CajueiroPalette, Kit) {
    let pal = if is_dark {
        CajueiroPalette::dark()
    } else {
        CajueiroPalette::light()
    };
    let kit = Kit::from_palette_focus(
        PaletteSeed {
            bg: pal.bg_app,
            fg: pal.text_primary,
            accent: pal.accent,
        },
        PaletteFocus::Accent,
    );
    (pal, kit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_is_dark_respects_preference_and_system() {
        assert!(!resolve_is_dark(ThemePreference::System, false));
        assert!(resolve_is_dark(ThemePreference::System, true));
        assert!(!resolve_is_dark(ThemePreference::Light, true));
        assert!(resolve_is_dark(ThemePreference::Dark, false));
    }
}
