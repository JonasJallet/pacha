use super::brush::Rgb;
use super::curve::{clamp, lerp};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pattern {
    #[default]
    Spots,
    Plain,
    Tabby,
    Siamese,
    Tuxedo,
    Calico,
}

impl Pattern {
    pub const ALL: [Pattern; 6] = [
        Pattern::Spots,
        Pattern::Plain,
        Pattern::Tabby,
        Pattern::Siamese,
        Pattern::Tuxedo,
        Pattern::Calico,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Pattern::Spots => "spots",
            Pattern::Plain => "plain",
            Pattern::Tabby => "tabby",
            Pattern::Siamese => "siamese",
            Pattern::Tuxedo => "tuxedo",
            Pattern::Calico => "calico",
        }
    }

    pub fn named(id: &str) -> Option<Pattern> {
        Pattern::ALL.into_iter().find(|pattern| pattern.id() == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Palette {
    pub(crate) ink: Rgb,
    pub(crate) light: Rgb,
    pub(crate) light_shade: Rgb,
    pub(crate) main: Rgb,
    pub(crate) main_shade: Rgb,
    pub(crate) main_soft: Rgb,
    pub(crate) stripe: Rgb,
    pub(crate) second: Rgb,
    pub(crate) muzzle: Rgb,
    pub(crate) eye: Rgb,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Tip {
    pub(super) from: f64,
    pub(super) color: Rgb,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outfit {
    pub(super) ink: Rgb,
    pub(super) eye: Rgb,
    pub(super) dark_head: bool,
    pub(super) body: Rgb,
    pub(super) shade: Rgb,
    pub(super) leg: Rgb,
    pub(super) leg_shade: Rgb,
    pub(super) paw: Rgb,
    pub(super) sleeve: Option<Rgb>,
    pub(super) tail: Rgb,
    pub(super) tip: Option<Tip>,
    pub(super) head: Rgb,
    pub(super) left_ear: Rgb,
    pub(super) right_ear: Rgb,
    pub(super) muzzle: Rgb,
    pub(super) stripes: Option<Rgb>,
    pub(super) masked: bool,
    pub(super) bib: Option<Rgb>,
    pub(super) back: Option<Rgb>,
    pub(super) flank: Option<Rgb>,
}

impl Outfit {
    pub(crate) fn new(palette: &Palette, pattern: Pattern) -> Outfit {
        let dark = Outfit {
            ink: palette.ink,
            eye: palette.eye,
            dark_head: true,
            body: palette.main,
            shade: palette.main_shade,
            leg: palette.main,
            leg_shade: palette.main_shade,
            paw: palette.main,
            sleeve: None,
            tail: palette.main,
            tip: None,
            head: palette.main,
            left_ear: palette.main,
            right_ear: palette.main,
            muzzle: palette.main_soft,
            stripes: None,
            masked: false,
            bib: None,
            back: None,
            flank: None,
        };
        let pale = Outfit {
            dark_head: false,
            body: palette.light,
            shade: palette.light_shade,
            leg: palette.light,
            leg_shade: palette.light_shade,
            paw: palette.light,
            head: palette.light,
            ..dark
        };
        match pattern {
            Pattern::Plain => dark,
            Pattern::Tabby => Outfit {
                stripes: Some(palette.stripe),
                ..dark
            },
            Pattern::Tuxedo => Outfit {
                paw: palette.light,
                muzzle: palette.light,
                bib: Some(palette.light),
                ..dark
            },
            Pattern::Siamese => Outfit {
                paw: palette.main,
                sleeve: Some(palette.main_shade),
                masked: true,
                ..pale
            },
            Pattern::Calico => Outfit {
                tip: Some(Tip {
                    from: 0.62,
                    color: palette.second,
                }),
                left_ear: palette.second,
                muzzle: palette.muzzle,
                back: Some(palette.main),
                flank: Some(palette.second),
                ..pale
            },
            Pattern::Spots => Outfit {
                tail: palette.light,
                tip: Some(Tip {
                    from: 0.38,
                    color: palette.main,
                }),
                left_ear: palette.main_soft,
                muzzle: palette.muzzle,
                back: Some(palette.main),
                ..pale
            },
        }
    }
}

pub(super) fn mix(from: Rgb, to: Rgb, share: f64) -> Rgb {
    let share = clamp(share, 0.0, 1.0);
    let blend = |from: u8, to: u8| lerp(f64::from(from), f64::from(to), share).round() as u8;
    let ([a, b, c], [d, e, f]) = (from, to);
    [blend(a, d), blend(b, e), blend(c, f)]
}

pub(super) fn dim([r, g, b]: Rgb) -> Rgb {
    let shade = |value: u8, share: f64| (f64::from(value) * share).round() as u8;
    [shade(r, 0.9412), shade(g, 0.8627), shade(b, 0.8549)]
}
