//! What a glass is made of on the screen: its fill, and the light and shade
//! that come in from its edges (`src/styles/glass.css`, `--kd-glass-edge`).
//! With both known, the colour behind it can be worked out from the colour
//! that shows ([`super::beside`]). Prism's glow is the reason this is more
//! than the fill: near its lower and right edge it is a third of what shows.

use super::GlassStyle;
use crate::appbar::Edge;
use crate::tone::Tone;

/// Each Scene's glow (`--kd-accent-glow`).
const GLOWS: [(&str, [u8; 4]); 8] = [
    ("focus", [0x7f, 0xd8, 0xc6, 0x8c]),
    ("game", [0xff, 0x9b, 0x82, 0x8c]),
    ("stream", [0xc6, 0xf2, 0x4e, 0x8c]),
    ("chill", [0xf5, 0xb3, 0x9a, 0x8c]),
    ("night", [0xff, 0xd9, 0x9a, 0x8c]),
    ("code", [0xcf, 0xc8, 0xff, 0x8c]),
    ("create", [0xff, 0xc2, 0xd8, 0x8c]),
    ("desktop", [0xb4, 0xcc, 0xff, 0x8c]),
];
/// `--kd-rim-shade`.
const SHADE_LIGHT: [u8; 4] = [0x16, 0x18, 0x1b, 0x14];
const SHADE_DARK: [u8; 4] = [0, 0, 0, 0x47];

/// An inner shadow, as CSS has it, in DIP.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Inner {
    colour: [u8; 4],
    x: f64,
    y: f64,
    blur: f64,
}

/// A glass in one tone. Colours are red, green, blue and alpha.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    fill: [u8; 4],
    /// The upper ones first.
    inner: Vec<Inner>,
}

impl Made {
    #[must_use]
    pub fn new(style: GlassStyle, tone: Tone, scene: &str, fill: [u8; 4]) -> Self {
        let shade = |y, blur| Inner {
            colour: match tone {
                Tone::Light => SHADE_LIGHT,
                Tone::Dark => SHADE_DARK,
            },
            x: 0.0,
            y,
            blur,
        };
        let glow = GLOWS.iter().find(|(name, _)| *name == scene);
        let inner = match style {
            GlassStyle::Clear => vec![shade(-2.0, 8.0)],
            GlassStyle::Frost => vec![shade(-1.5, 2.0)],
            GlassStyle::Solid => vec![shade(-1.0, 1.0)],
            GlassStyle::Prism => glow
                .map(|(_, colour)| Inner {
                    colour: *colour,
                    x: -6.0,
                    y: -8.0,
                    blur: 14.0,
                })
                .into_iter()
                .chain([shade(-1.5, 2.0)])
                .collect(),
        };
        Self { fill, inner }
    }

    /// All of it as one colour, `deep` DIP into the glass from the side away
    /// from the screen's `edge`, and away from the glass's corners.
    #[must_use]
    pub fn at(&self, edge: Edge, deep: f64) -> [f64; 4] {
        let whole = |colour: [u8; 4]| colour.map(|part| f64::from(part) / 255.0);
        // CSS draws them within the border.
        let deep = deep - 1.0;
        let mut made = whole(self.fill);
        for inner in self.inner.iter().rev() {
            // How far from that side the shadow is at half its strength.
            let half = match edge {
                Edge::Bottom => inner.y,
                Edge::Top => -inner.y,
                Edge::Left => -inner.x,
                Edge::Right => inner.x,
            };
            let [red, green, blue, alpha] = whole(inner.colour);
            // A blur is a Gaussian, half as wide as CSS says; this is its
            // sum to within a percent.
            let strength = 1.0 / (1.0 + (1.702 * (deep - half) / (inner.blur / 2.0)).exp());
            made = over([red, green, blue, alpha * strength], made);
        }
        made
    }
}

/// `upper` over `lower`, as one colour.
fn over(upper: [f64; 4], lower: [f64; 4]) -> [f64; 4] {
    let left = lower[3] * (1.0 - upper[3]);
    let alpha = upper[3] + left;
    let part = |at: usize| {
        if alpha > 0.0 {
            (upper[at] * upper[3] + lower[at] * left) / alpha
        } else {
            0.0
        }
    };
    [part(0), part(1), part(2), alpha]
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKENS: &str = include_str!("../../../../src/styles/tokens.css");
    const GLASS: &str = include_str!("../../../../src/styles/glass.css");

    fn hex(colour: [u8; 4]) -> String {
        let [red, green, blue, alpha] = colour;
        format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}")
    }

    /// The numbers here are the pages' own.
    #[test]
    fn the_glass_is_made_as_the_pages_draw_it() {
        for (scene, glow) in GLOWS {
            let rules = TOKENS.split(&format!("[data-scene=\"{scene}\"] {{")).nth(1);
            let rule = rules.and_then(|rest| rest.split('}').next());
            let line = format!("--kd-accent-glow: {};", hex(glow));
            assert!(rule.is_some_and(|rule| rule.contains(&line)), "{scene}");
        }
        for (tone, shade) in [("light", SHADE_LIGHT), ("dark", SHADE_DARK)] {
            let rules = TOKENS.split(&format!("[data-tone=\"{tone}\"] {{")).nth(1);
            let rule = rules.and_then(|rest| rest.split('}').next());
            let line = format!("--kd-rim-shade: {};", hex(shade));
            assert!(rule.is_some_and(|rule| rule.contains(&line)), "{tone}");
        }
        for edge in [
            "inset 0 -2px 8px var(--kd-rim-shade)",
            "inset -6px -8px 14px var(--kd-accent-glow)",
            "inset 0 -1.5px 2px var(--kd-rim-shade)",
            "inset 0 -1px 1px var(--kd-rim-shade)",
        ] {
            assert!(GLASS.contains(edge), "{edge}");
        }
    }

    /// Prism glows in from the lower right: not where a dock at the bottom
    /// is read, a lot where one at the top is.
    #[test]
    fn the_glow_comes_from_the_lower_right() {
        let made = Made::new(GlassStyle::Prism, Tone::Dark, "desktop", [14, 16, 20, 61]);
        let fill = 61.0 / 255.0;
        assert!(made.at(Edge::Bottom, 4.0)[3] < fill + 0.04);
        assert!(made.at(Edge::Right, 4.0)[3] < fill + 0.07);
        assert!(made.at(Edge::Top, 4.0)[3] > fill + 0.25);
        assert!(made.at(Edge::Left, 4.0)[3] > fill + 0.2);
    }
}
