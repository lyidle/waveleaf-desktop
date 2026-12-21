use serde::{Deserialize, Serialize};
#[derive(Default, Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    pub tone: u8,
    pub flip: bool,
    pub contrast: i16,
    pub format: u8,
    /// Text, accent, muted text, selection, backdrop, paper, in light and dark mode.
    pub overrides: [[Option<u32>; 6]; 2],
}
#[derive(Clone, Copy, Debug)]
pub struct Hsb {
    pub h: f32,
    pub s: f32,
    pub b: f32,
}
impl Hsb {
    pub fn from_rgb(color: u32) -> Self {
        let c = |n: u32| ((color >> n) & 255) as f32 / 255.;
        let (r, g, b) = (c(16), c(8), c(0));
        let hi = r.max(g).max(b);
        let d = hi - r.min(g).min(b);
        let hue = if d == 0. {
            0.
        } else if hi == r {
            ((g - b) / d).rem_euclid(6.)
        } else if hi == g {
            (b - r) / d + 2.
        } else {
            (r - g) / d + 4.
        };
        Self {
            h: hue * 60.,
            s: if hi == 0. { 0. } else { d / hi },
            b: hi,
        }
    }
    pub fn rgb(self) -> u32 {
        let f = |n: f32| {
            let k = (n + self.h / 60.).rem_euclid(6.);
            let v = self.b * (1. - self.s * k.min(4. - k).clamp(0., 1.));
            (v.clamp(0., 1.) * 255.).round() as u32
        };
        (f(5.) << 16) | (f(3.) << 8) | f(1.)
    }
    pub fn hue(h: f32) -> Self {
        Self { h, s: 1., b: 1. }
    }
    pub fn themed(mut self, opts: Tuning) -> Self {
        if opts.flip {
            self.h = (self.h + 180.) % 360.
        }
        match opts.tone {
            1 => {
                self.s *= 0.50;
                self.b = 0.25 + self.b * 0.74;
            }
            2 => {
                self.s = (self.s * 1.26 + 0.08).min(1.);
                self.b = self.b.max(0.73);
            }
            3 => {
                self.s = 0.;
                self.b = 0.20 + self.b * 0.55;
            }
            _ => {}
        }
        self
    }
    pub fn values(self, format: u8) -> [String; 3] {
        let rgb = self.rgb();
        let number = |v: f32| {
            format!("{v:.1}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string()
        };
        match format {
            1 => [number(self.h), number(self.s * 100.), number(self.b * 100.)],
            2 => [
                (rgb >> 16).to_string(),
                ((rgb >> 8) & 255).to_string(),
                (rgb & 255).to_string(),
            ],
            _ => [format!("#{rgb:06X}"), String::new(), String::new()],
        }
    }
    pub fn formatted(self, format: u8) -> String {
        let [a, b, c] = self.values(format);
        match format {
            1 => format!("hsb({a}, {b}%, {c}%)"),
            2 => format!("rgb({a}, {b}, {c})"),
            _ => a,
        }
    }
    pub fn read(format: u8, inputs: [String; 3]) -> Option<Self> {
        let [a, b, c] = inputs.map(|s| s.trim().to_string());
        match format {
            0 => {
                let s = a.strip_prefix('#').unwrap_or(&a);
                if s.len() != 6 || !s.bytes().all(|v| v.is_ascii_hexdigit()) {
                    return None;
                }
                Some(Self::from_rgb(u32::from_str_radix(s, 16).ok()?))
            }
            1 => {
                let h = a.trim_end_matches('°').parse::<f32>().ok()?;
                let s = b.trim_end_matches('%').parse::<f32>().ok()?;
                let v = c.trim_end_matches('%').parse::<f32>().ok()?;
                if !(0.0..=360.0).contains(&h)
                    || !(0.0..=100.0).contains(&s)
                    || !(0.0..=100.0).contains(&v)
                {
                    return None;
                }
                Some(Self {
                    h,
                    s: s / 100.,
                    b: v / 100.,
                })
            }
            2 => Some(Self::from_rgb(
                ((a.parse::<u8>().ok()? as u32) << 16)
                    | ((b.parse::<u8>().ok()? as u32) << 8)
                    | c.parse::<u8>().ok()? as u32,
            )),
            _ => None,
        }
    }
}
pub fn blend(a: u32, b: u32, weight: u32) -> u32 {
    let mut v = 0;
    for bit in [0, 8, 16] {
        v |= ((((a >> bit) & 255) * (100 - weight) + ((b >> bit) & 255) * weight) / 100) << bit
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_formats_and_opaque_values() {
        let sample = Hsb::from_rgb(0x1677ff);
        assert_eq!(sample.formatted(0), "#1677FF");
        assert_eq!(sample.formatted(2), "rgb(22, 119, 255)");
        for c in [
            0, 1, 0xff0000, 0xff00ff, 0x1677ff, 0x00ff00, 0xffffff, 0x808080, 0xd19d04, 0xabcdef,
        ] {
            let h = Hsb::from_rgb(c);
            assert_eq!(h.rgb(), c);
            for mode in 0..3 {
                assert_eq!(Hsb::read(mode, h.values(mode)).unwrap().rgb(), c);
            }
        }
        assert!(Hsb::read(0, ["#1677FF50".into(), "".into(), "".into()]).is_none());
        assert!(Hsb::read(1, ["361".into(), "0".into(), "0".into()]).is_none());
        assert!(Hsb::read(2, ["256".into(), "0".into(), "0".into()]).is_none());
    }
    #[test]
    fn tones_apply_to_original() {
        let seed = Hsb::from_rgb(0xff0000);
        assert_eq!(
            seed.themed(Tuning {
                flip: true,
                ..Default::default()
            })
            .rgb(),
            0x00ffff
        );
        assert_eq!(
            seed.themed(Tuning {
                tone: 3,
                ..Default::default()
            })
            .s,
            0.
        );
        assert_eq!(seed.rgb(), 0xff0000);
    }
}
