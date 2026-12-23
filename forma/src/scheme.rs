//! Semantic colour roles (docs/DESIGN.md §2–3).

use crate::color::Color;
use material_colors::{color::Rgb, dynamic_color::Variant as McVariant, theme::ThemeBuilder};

/// Scheme generation style (DESIGN §3, step 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Variant {
    #[default]
    TonalSpot,
    Vibrant,
    Expressive,
    Monochrome,
    Fidelity,
}

impl Variant {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "tonal-spot" => Self::TonalSpot,
            "vibrant" => Self::Vibrant,
            "expressive" => Self::Expressive,
            "monochrome" => Self::Monochrome,
            "fidelity" => Self::Fidelity,
            _ => return None,
        })
    }

    /// The name used in theme files (inverse of [`Variant::parse`]).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TonalSpot => "tonal-spot",
            Self::Vibrant => "vibrant",
            Self::Expressive => "expressive",
            Self::Monochrome => "monochrome",
            Self::Fidelity => "fidelity",
        }
    }

    fn material(self) -> McVariant {
        match self {
            Self::TonalSpot => McVariant::TonalSpot,
            Self::Vibrant => McVariant::Vibrant,
            Self::Expressive => McVariant::Expressive,
            Self::Monochrome => McVariant::Monochrome,
            Self::Fidelity => McVariant::Fidelity,
        }
    }
}

macro_rules! roles {
    ($($field:ident = $name:literal),* $(,)?) => {
        /// The semantic colour roles every Skew component draws with.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct Scheme {
            $(pub $field: Color,)*
        }

        impl Scheme {
            /// Every role as `(token name, colour)`, in declaration order.
            pub fn roles(&self) -> Vec<(&'static str, Color)> {
                vec![$(($name, self.$field),)*]
            }

            /// Mutable access to a role by token name (`on-surface`, …).
            pub fn role_mut(&mut self, name: &str) -> Option<&mut Color> {
                match name {
                    $($name => Some(&mut self.$field),)*
                    _ => None,
                }
            }

            fn from_material(s: &material_colors::scheme::Scheme) -> Self {
                Self { $($field: conv(s.$field),)* }
            }
        }
    };
}

roles! {
    surface = "surface",
    surface_dim = "surface-dim",
    surface_bright = "surface-bright",
    surface_container_lowest = "surface-container-lowest",
    surface_container_low = "surface-container-low",
    surface_container = "surface-container",
    surface_container_high = "surface-container-high",
    surface_container_highest = "surface-container-highest",
    on_surface = "on-surface",
    on_surface_variant = "on-surface-variant",
    primary = "primary",
    on_primary = "on-primary",
    primary_container = "primary-container",
    on_primary_container = "on-primary-container",
    secondary = "secondary",
    on_secondary = "on-secondary",
    secondary_container = "secondary-container",
    on_secondary_container = "on-secondary-container",
    tertiary = "tertiary",
    on_tertiary = "on-tertiary",
    tertiary_container = "tertiary-container",
    on_tertiary_container = "on-tertiary-container",
    error = "error",
    on_error = "on-error",
    error_container = "error-container",
    on_error_container = "on-error-container",
    outline = "outline",
    outline_variant = "outline-variant",
    inverse_surface = "inverse-surface",
    inverse_on_surface = "inverse-on-surface",
    scrim = "scrim",
    shadow = "shadow",
}

fn conv(c: Rgb) -> Color {
    Color::rgb(c.red, c.green, c.blue)
}

/// Foreground/background pairs that carry text, and the WCAG minimum each needs.
const TEXT_PAIRS: &[(&str, &str)] = &[
    ("on-surface", "surface"),
    ("on-surface", "surface-container-lowest"),
    ("on-surface", "surface-container-low"),
    ("on-surface", "surface-container"),
    ("on-surface", "surface-container-high"),
    ("on-surface", "surface-container-highest"),
    ("on-surface-variant", "surface"),
    ("on-surface-variant", "surface-container"),
    ("on-primary", "primary"),
    ("on-primary-container", "primary-container"),
    ("on-secondary", "secondary"),
    ("on-secondary-container", "secondary-container"),
    ("on-tertiary", "tertiary"),
    ("on-tertiary-container", "tertiary-container"),
    ("on-error", "error"),
    ("on-error-container", "error-container"),
    ("inverse-on-surface", "inverse-surface"),
];
/// Body text (WCAG 1.4.3 AA).
pub const TEXT_CONTRAST: f64 = 4.5;

/// A failing foreground/background pair.
#[derive(Debug, Clone, PartialEq)]
pub struct ContrastIssue {
    pub foreground: &'static str,
    pub background: &'static str,
    pub ratio: f64,
}

impl Scheme {
    /// Generates a scheme from a seed colour with Material 3 colour science (D-011).
    pub fn from_seed(seed: Color, variant: Variant, dark: bool) -> Self {
        let theme = ThemeBuilder::with_source(Rgb::new(seed.r, seed.g, seed.b))
            .variant(variant.material())
            .build();
        Self::from_material(if dark {
            &theme.schemes.dark
        } else {
            &theme.schemes.light
        })
    }

    fn get(&self, name: &str) -> Color {
        self.roles()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, c)| c)
            .expect("role names in TEXT_PAIRS are valid")
    }

    /// Text pairs below [`TEXT_CONTRAST`].
    pub fn contrast_issues(&self) -> Vec<ContrastIssue> {
        TEXT_PAIRS
            .iter()
            .filter_map(|&(fg, bg)| {
                let ratio = self.get(fg).contrast(self.get(bg));
                (ratio < TEXT_CONTRAST).then_some(ContrastIssue {
                    foreground: fg,
                    background: bg,
                    ratio,
                })
            })
            .collect()
    }

    /// Moves failing foregrounds toward black or white (whichever gains contrast) until
    /// every text pair passes (DESIGN §3 step 4: tones are adjusted whatever the palette).
    /// Returns the roles that were changed.
    pub fn enforce_contrast(&mut self) -> Vec<&'static str> {
        let mut changed = Vec::new();
        // A foreground can sit on several backgrounds; repeat until stable.
        for _ in 0..TEXT_PAIRS.len() {
            let issues = self.contrast_issues();
            if issues.is_empty() {
                break;
            }
            for issue in issues {
                let bg = self.get(issue.background);
                let fg = self.get(issue.foreground);
                let toward = if bg.luminance() > 0.18 {
                    Color::rgb(0, 0, 0)
                } else {
                    Color::rgb(255, 255, 255)
                };
                let mut t = 0.0;
                let mut new = fg;
                while new.contrast(bg) < TEXT_CONTRAST && t < 1.0 {
                    t += 0.02;
                    new = fg.mix(toward, t);
                }
                *self.role_mut(issue.foreground).expect("valid role") = new;
                if !changed.contains(&issue.foreground) {
                    changed.push(issue.foreground);
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AMBER: Color = Color::rgb(0xFF, 0xB5, 0x47);

    #[test]
    fn generated_schemes_pass_contrast() {
        for dark in [false, true] {
            for v in [
                Variant::TonalSpot,
                Variant::Vibrant,
                Variant::Expressive,
                Variant::Monochrome,
                Variant::Fidelity,
            ] {
                let s = Scheme::from_seed(AMBER, v, dark);
                assert!(
                    s.contrast_issues().is_empty(),
                    "{v:?} dark={dark}: {:?}",
                    s.contrast_issues()
                );
            }
        }
    }

    #[test]
    fn dark_scheme_is_dark() {
        let s = Scheme::from_seed(AMBER, Variant::TonalSpot, true);
        assert!(s.surface.luminance() < 0.05);
        assert!(s.on_surface.luminance() > 0.6);
    }

    #[test]
    fn enforce_fixes_a_bad_handcrafted_pair() {
        let mut s = Scheme::from_seed(AMBER, Variant::TonalSpot, true);
        s.on_surface = s.surface.mix(Color::rgb(255, 255, 255), 0.2);
        assert!(!s.contrast_issues().is_empty());
        let changed = s.enforce_contrast();
        assert!(changed.contains(&"on-surface"));
        assert!(s.contrast_issues().is_empty());
    }

    #[test]
    fn roles_are_addressable_by_token_name() {
        let mut s = Scheme::from_seed(AMBER, Variant::TonalSpot, true);
        assert_eq!(s.roles().len(), 32);
        *s.role_mut("outline").unwrap() = Color::rgb(1, 2, 3);
        assert_eq!(s.outline, Color::rgb(1, 2, 3));
        assert!(s.role_mut("nope").is_none());
    }
}
