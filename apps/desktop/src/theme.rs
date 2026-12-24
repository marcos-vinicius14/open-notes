use rune::color::hex;
use rune::{Color, Family, TextStyle};
use rune_kit::{Kit, MarkdownStyle, PaletteFocus, PaletteSeed};

use crate::config::{AccentColor, AppFontFamily, AppPreferences, ThemeId, ThemePreference};

#[derive(Clone, Copy, Debug)]
pub struct ThemeMeta {
    pub id: ThemeId,
    pub name: &'static str,
    pub short_name: &'static str,
    pub description: &'static str,
    pub is_dark: bool,
    pub swatches: [&'static str; 3],
}

pub const ALL_THEMES: &[ThemeMeta] = &[
    ThemeMeta {
        id: ThemeId::OpenNotesDefault,
        name: "Open Notes (Default)",
        short_name: "Default Theme",
        description: "Warm earth, cream, terracotta accents",
        is_dark: false,
        swatches: ["#C85232", "#FAF7F2", "#2A221E"],
    },
    ThemeMeta {
        id: ThemeId::OpenNotesDark,
        name: "Open Notes Dark (Noite)",
        short_name: "Dark (Noite)",
        description: "Deep charcoal, amber, warm rust accents",
        is_dark: true,
        swatches: ["#1E1B18", "#E07A5F", "#C85232"],
    },
    ThemeMeta {
        id: ThemeId::ForestSage,
        name: "Forest Sage",
        short_name: "Forest Sage",
        description: "Calming eucalyptus green, moss, off-white",
        is_dark: false,
        swatches: ["#4D725E", "#DDE3DA", "#25332C"],
    },
    ThemeMeta {
        id: ThemeId::NordicSlate,
        name: "Nordic Slate",
        short_name: "Nordic Slate",
        description: "Clean arctic blues, cool slate, frosty light",
        is_dark: false,
        swatches: ["#4A5D6E", "#8FA0B0", "#ECEFF4"],
    },
    ThemeMeta {
        id: ThemeId::MidnightInk,
        name: "Midnight Ink",
        short_name: "Midnight Ink",
        description: "High-contrast dark ink, deep indigo, silver",
        is_dark: true,
        swatches: ["#12141C", "#4F5D75", "#E2E8F0"],
    },
    ThemeMeta {
        id: ThemeId::SepiaPaper,
        name: "Sepia Paper",
        short_name: "Sepia Paper",
        description: "Vintage aged paper, warm cedar, tobacco brown",
        is_dark: false,
        swatches: ["#F4EAD4", "#A66E4E", "#3D291D"],
    },
];

#[derive(Clone, Copy, Debug)]
pub struct AccentMeta {
    pub id: AccentColor,
    pub label: &'static str,
    pub swatch: &'static str,
}

pub const ALL_ACCENTS: &[AccentMeta] = &[
    AccentMeta {
        id: AccentColor::Terracotta,
        label: "Terracotta",
        swatch: "#C85232",
    },
    AccentMeta {
        id: AccentColor::AmberGold,
        label: "Amber Gold",
        swatch: "#D99326",
    },
    AccentMeta {
        id: AccentColor::ForestGreen,
        label: "Forest Green",
        swatch: "#4A725A",
    },
    AccentMeta {
        id: AccentColor::SlateBlue,
        label: "Slate Blue",
        swatch: "#5B738C",
    },
    AccentMeta {
        id: AccentColor::DeepRose,
        label: "Deep Rose",
        swatch: "#B04862",
    },
    AccentMeta {
        id: AccentColor::MonospaceBlack,
        label: "Monospace Black",
        swatch: "#232120",
    },
];

pub fn theme_meta(id: ThemeId) -> &'static ThemeMeta {
    ALL_THEMES
        .iter()
        .find(|m| m.id == id)
        .unwrap_or(&ALL_THEMES[0])
}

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
    pub is_dark: bool,
}

pub fn c(value: &str) -> Color {
    hex(value).expect("valid Cajueiro hex color")
}

impl CajueiroPalette {
    pub fn for_theme(id: ThemeId) -> Self {
        match id {
            ThemeId::OpenNotesDefault => Self::light(),
            ThemeId::OpenNotesDark => Self::dark(),
            ThemeId::ForestSage => Self::forest_sage(),
            ThemeId::NordicSlate => Self::nordic_slate(),
            ThemeId::MidnightInk => Self::midnight_ink(),
            ThemeId::SepiaPaper => Self::sepia_paper(),
        }
    }

    /// Open Notes (Default) — Warm earth, cream, terracotta accents
    pub fn light() -> Self {
        Self {
            bg_app: c("#FAF7F2"),
            bg_sidebar: c("#F4EFE7"),
            bg_surface: c("#FFFFFF"),
            bg_hover: c("#EDE5DA"),
            bg_active: c("#EFE2D6"),
            bg_code: c("#F4EDE4"),
            bg_quote: c("#F7F2EA"),
            bg_error: c("#FDF2F0"),
            text_primary: c("#2A221E"),
            text_secondary: c("#5E524A"),
            text_muted: c("#8C7F74"),
            text_code: c("#B24326"),
            text_error: c("#B42318"),
            text_on_accent: c("#FFFFFF"),
            accent: c("#C85232"),
            accent_hover: c("#AD4225"),
            accent_subtle: c("#F4E1D8"),
            leaf: c("#3E7B54"),
            sun: c("#D99326"),
            border_subtle: c("#E6DDD1"),
            border_strong: c("#D4C8B9"),
            danger_hover: c("#912018"),
            is_dark: false,
        }
    }

    /// Open Notes Dark (Noite) — Deep charcoal, amber, warm rust accents
    pub fn dark() -> Self {
        Self {
            bg_app: c("#1E1B18"),
            bg_sidebar: c("#171412"),
            bg_surface: c("#26221E"),
            bg_hover: c("#302B26"),
            bg_active: c("#3A2E27"),
            bg_code: c("#24201C"),
            bg_quote: c("#221E1A"),
            bg_error: c("#361B18"),
            text_primary: c("#F1ECE5"),
            text_secondary: c("#BDB2A7"),
            text_muted: c("#8B8075"),
            text_code: c("#EE9275"),
            text_error: c("#F97066"),
            text_on_accent: c("#FFFFFF"),
            accent: c("#E07A5F"),
            accent_hover: c("#EA8E76"),
            accent_subtle: c("#3D251C"),
            leaf: c("#6BAE82"),
            sun: c("#E5A94C"),
            border_subtle: c("#302A24"),
            border_strong: c("#453D35"),
            danger_hover: c("#912018"),
            is_dark: true,
        }
    }

    /// Forest Sage — Calming eucalyptus green, moss, off-white
    pub fn forest_sage() -> Self {
        Self {
            bg_app: c("#F5F7F3"),
            bg_sidebar: c("#EAEFE8"),
            bg_surface: c("#FFFFFF"),
            bg_hover: c("#DDE3DA"),
            bg_active: c("#D4DFD1"),
            bg_code: c("#E8EDE5"),
            bg_quote: c("#EEF2EC"),
            bg_error: c("#FDF2F0"),
            text_primary: c("#25332C"),
            text_secondary: c("#4E6056"),
            text_muted: c("#77897F"),
            text_code: c("#39614B"),
            text_error: c("#B42318"),
            text_on_accent: c("#FFFFFF"),
            accent: c("#4D725E"),
            accent_hover: c("#3E5E4D"),
            accent_subtle: c("#DCE7DF"),
            leaf: c("#3E7B54"),
            sun: c("#C78A2C"),
            border_subtle: c("#D7DFD3"),
            border_strong: c("#C1CCBC"),
            danger_hover: c("#912018"),
            is_dark: false,
        }
    }

    /// Nordic Slate — Clean arctic blues, cool slate, frosty light
    pub fn nordic_slate() -> Self {
        Self {
            bg_app: c("#F4F6F9"),
            bg_sidebar: c("#ECEFF4"),
            bg_surface: c("#FFFFFF"),
            bg_hover: c("#E1E6EE"),
            bg_active: c("#D9E2EC"),
            bg_code: c("#E7ECF2"),
            bg_quote: c("#EDF1F6"),
            bg_error: c("#FDF2F0"),
            text_primary: c("#222C36"),
            text_secondary: c("#4A5D6E"),
            text_muted: c("#7A8C9E"),
            text_code: c("#3B5570"),
            text_error: c("#B42318"),
            text_on_accent: c("#FFFFFF"),
            accent: c("#4A5D6E"),
            accent_hover: c("#3B4C5B"),
            accent_subtle: c("#DCE5EE"),
            leaf: c("#3B7A5D"),
            sun: c("#C98A2B"),
            border_subtle: c("#D8DFE8"),
            border_strong: c("#C1CBD8"),
            danger_hover: c("#912018"),
            is_dark: false,
        }
    }

    /// Midnight Ink — High-contrast dark ink, deep indigo, silver
    pub fn midnight_ink() -> Self {
        Self {
            bg_app: c("#12141C"),
            bg_sidebar: c("#0D0F16"),
            bg_surface: c("#191C26"),
            bg_hover: c("#222634"),
            bg_active: c("#272D3F"),
            bg_code: c("#1A1E29"),
            bg_quote: c("#171A24"),
            bg_error: c("#33181D"),
            text_primary: c("#E2E8F0"),
            text_secondary: c("#A4B0C2"),
            text_muted: c("#718096"),
            text_code: c("#94A9D6"),
            text_error: c("#F97066"),
            text_on_accent: c("#FFFFFF"),
            accent: c("#5C7199"),
            accent_hover: c("#6D83AD"),
            accent_subtle: c("#232A3E"),
            leaf: c("#5CA885"),
            sun: c("#E0A94F"),
            border_subtle: c("#232836"),
            border_strong: c("#333B4F"),
            danger_hover: c("#912018"),
            is_dark: true,
        }
    }

    /// Sepia Paper — Vintage aged paper, warm cedar, tobacco brown
    pub fn sepia_paper() -> Self {
        Self {
            bg_app: c("#F4EAD4"),
            bg_sidebar: c("#ECE0C7"),
            bg_surface: c("#FAF3E3"),
            bg_hover: c("#E3D4B7"),
            bg_active: c("#E6D1B3"),
            bg_code: c("#E9DEC5"),
            bg_quote: c("#EFE4CC"),
            bg_error: c("#F9E5DE"),
            text_primary: c("#3D291D"),
            text_secondary: c("#6B4E3B"),
            text_muted: c("#8E725E"),
            text_code: c("#8E5535"),
            text_error: c("#A62619"),
            text_on_accent: c("#FFFFFF"),
            accent: c("#A66E4E"),
            accent_hover: c("#8D5B3F"),
            accent_subtle: c("#E8D3BD"),
            leaf: c("#4B734E"),
            sun: c("#B97E24"),
            border_subtle: c("#DCCCB0"),
            border_strong: c("#C7B493"),
            danger_hover: c("#801D13"),
            is_dark: false,
        }
    }

    pub fn with_accent(mut self, accent: AccentColor) -> Self {
        let (main, hover, subtle, code, on_accent) = if self.is_dark {
            match accent {
                AccentColor::Terracotta => ("#E07A5F", "#EA8E76", "#3D251C", "#EE9275", "#FFFFFF"),
                AccentColor::AmberGold => ("#E5A94C", "#EDB866", "#382C18", "#F0BE6D", "#1E1B18"),
                AccentColor::ForestGreen => ("#6FA684", "#82B696", "#1E3026", "#88BD9C", "#121A15"),
                AccentColor::SlateBlue => ("#7F9AB8", "#94AEC9", "#1F2B38", "#9EB6CF", "#12171E"),
                AccentColor::DeepRose => ("#D66D87", "#E0849B", "#3A2027", "#E38FA3", "#FFFFFF"),
                AccentColor::MonospaceBlack => {
                    ("#E6E2DE", "#F4F1EE", "#33302D", "#D6CFC8", "#171412")
                }
            }
        } else {
            match accent {
                AccentColor::Terracotta => ("#C85232", "#AD4225", "#F4E1D8", "#B24326", "#FFFFFF"),
                AccentColor::AmberGold => ("#C9821E", "#AD6D14", "#F6E8CC", "#9E6312", "#FFFFFF"),
                AccentColor::ForestGreen => ("#4A725A", "#3B5D49", "#DCE8E0", "#385A45", "#FFFFFF"),
                AccentColor::SlateBlue => ("#4E6884", "#3E546C", "#DCE5EE", "#3D556E", "#FFFFFF"),
                AccentColor::DeepRose => ("#B04862", "#943A51", "#F2DCE2", "#963950", "#FFFFFF"),
                AccentColor::MonospaceBlack => {
                    ("#232120", "#3A3735", "#E5E2DE", "#2F2C2A", "#FFFFFF")
                }
            }
        };
        self.accent = c(main);
        self.accent_hover = c(hover);
        self.accent_subtle = c(subtle);
        self.text_code = c(code);
        self.text_on_accent = c(on_accent);
        self
    }
}

pub fn resolve_is_dark(pref: ThemePreference, system_dark: bool) -> bool {
    match pref {
        ThemePreference::System => system_dark,
        ThemePreference::Light => false,
        ThemePreference::Dark => true,
    }
}

pub fn resolve_theme_id(prefs: &AppPreferences, system_dark: bool) -> ThemeId {
    if prefs.sync_theme_with_os {
        if system_dark {
            ThemeId::OpenNotesDark
        } else {
            ThemeId::OpenNotesDefault
        }
    } else {
        prefs.theme_id
    }
}

pub fn ui_font_family(font: AppFontFamily) -> Family {
    match font {
        AppFontFamily::Inter => Family::Sans,
        AppFontFamily::SystemMono => Family::SystemMono,
    }
}

pub fn editor_text_style(prefs: &AppPreferences, kit: &Kit) -> TextStyle {
    let base_size = prefs.font_size as f32;
    let line_height = (base_size * 1.6).round();
    match prefs.font_family {
        AppFontFamily::Inter => TextStyle {
            family: Family::Sans,
            size: base_size,
            weight: kit.ty.body.weight,
            line_height,
            ..kit.ty.body
        },
        AppFontFamily::SystemMono => TextStyle {
            family: Family::SystemMono,
            size: base_size,
            weight: kit.ty.mono.weight,
            line_height,
            ..kit.ty.mono
        },
    }
}

pub fn build_markdown_style(
    prefs: &AppPreferences,
    pal: &CajueiroPalette,
    kit: &Kit,
) -> MarkdownStyle {
    let base = prefs.font_size as f32;
    let family = ui_font_family(prefs.font_family);
    let body_font = TextStyle {
        family,
        size: base,
        weight: kit.ty.body.weight,
        line_height: (base * 1.6).round(),
        ..kit.ty.body
    };
    let h1_size = base + 14.0;
    let h1 = TextStyle {
        family,
        size: h1_size,
        weight: 600.0,
        line_height: (h1_size * 1.25).round(),
        ..kit.ty.body_medium
    };
    let h2_size = base + 8.0;
    let h2 = TextStyle {
        family,
        size: h2_size,
        weight: 600.0,
        line_height: (h2_size * 1.3).round(),
        ..kit.ty.body_medium
    };
    let h3_size = base + 4.0;
    let h3 = TextStyle {
        family,
        size: h3_size,
        weight: 600.0,
        line_height: (h3_size * 1.35).round(),
        ..kit.ty.body_medium
    };
    let code_size = (base - 1.0).max(11.0);
    let code_font = TextStyle {
        family: Family::SystemMono,
        size: code_size,
        weight: kit.ty.mono.weight,
        line_height: (code_size * 1.55).round(),
        ..kit.ty.mono
    };

    MarkdownStyle::from_kit(kit)
        .text(pal.text_primary)
        .muted(pal.text_muted)
        .heading_color(pal.text_primary)
        .link(pal.accent)
        .inline_code_bg(pal.bg_code)
        .inline_code_text(pal.text_code)
        .code_block(pal.bg_code, pal.border_subtle)
        .code_block_text(pal.text_primary)
        .quote(pal.border_strong, 3.0, 12.0, pal.text_secondary)
        .rule(pal.border_subtle)
        .body_font(body_font)
        .heading_font(1, h1)
        .heading_font(2, h2)
        .heading_font(3, h3)
        .code_block_font(code_font)
}

pub fn build_theme_for_prefs(
    prefs: &AppPreferences,
    system_dark: bool,
) -> (ThemeId, CajueiroPalette, Kit, MarkdownStyle) {
    let resolved_id = resolve_theme_id(prefs, system_dark);
    let pal = CajueiroPalette::for_theme(resolved_id).with_accent(prefs.accent_color);
    let scale = (prefs.font_size as f32 / 14.0).clamp(0.75, 1.75);
    let kit = Kit::from_palette_focus(
        PaletteSeed {
            bg: pal.bg_app,
            fg: pal.text_primary,
            accent: pal.accent,
        },
        PaletteFocus::Accent,
    )
    .with_text_scale(scale);
    let md_style = build_markdown_style(prefs, &pal, &kit);
    (resolved_id, pal, kit, md_style)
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

    #[test]
    fn resolve_theme_id_honors_os_sync_and_manual_selection() {
        let mut prefs = AppPreferences::default();
        assert_eq!(resolve_theme_id(&prefs, false), ThemeId::OpenNotesDefault);
        assert_eq!(resolve_theme_id(&prefs, true), ThemeId::OpenNotesDark);

        prefs.sync_theme_with_os = false;
        prefs.theme_id = ThemeId::ForestSage;
        assert_eq!(resolve_theme_id(&prefs, true), ThemeId::ForestSage);
        assert_eq!(resolve_theme_id(&prefs, false), ThemeId::ForestSage);
    }

    #[test]
    fn all_themes_and_accents_build_valid_palettes_and_markdown_styles() {
        assert_eq!(ALL_THEMES.len(), 6);
        assert_eq!(ALL_ACCENTS.len(), 6);
        for theme_meta in ALL_THEMES {
            for accent_meta in ALL_ACCENTS {
                let prefs = AppPreferences {
                    theme_id: theme_meta.id,
                    sync_theme_with_os: false,
                    accent_color: accent_meta.id,
                    font_size: 16,
                    ..Default::default()
                };
                let (resolved_id, pal, _kit, _md) = build_theme_for_prefs(&prefs, false);
                assert_eq!(resolved_id, theme_meta.id);
                assert_ne!(pal.accent, pal.bg_app);
            }
        }
        // Monospace Black on dark theme must remain legible against dark background
        let dark_mono = AppPreferences {
            theme_id: ThemeId::MidnightInk,
            sync_theme_with_os: false,
            accent_color: AccentColor::MonospaceBlack,
            ..Default::default()
        };
        let (_, pal, _, _) = build_theme_for_prefs(&dark_mono, true);
        assert_ne!(pal.accent, pal.text_on_accent);
    }
}
