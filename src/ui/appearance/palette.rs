use crate::domain::color::{Hsb, Tuning};
use crate::{
    domain::config::Config,
    ui::style::{Ink, blend},
};
#[derive(Clone, Copy)]
pub struct Draft {
    pub seed: Hsb,
    pub mode: u8,
    pub tune: Tuning,
    pub reference: Option<crate::domain::themes::Preset>,
}
impl Draft {
    pub fn from(c: &Config) -> Self {
        Self::scheme(&c.colors.active(), c.mode)
    }
    pub fn scheme(s: &crate::domain::themes::Scheme, mode: u8) -> Self {
        Self {
            seed: Hsb::from_rgb(s.color),
            mode,
            tune: s.tune,
            reference: crate::domain::themes::original(&s.name),
        }
    }
    pub fn ink(self, dark: bool) -> Ink {
        let sample = self.reference.filter(|p| p.seed == self.seed.rgb());
        let origin = if dark {
            sample.map_or(self.seed, |p| Hsb::from_rgb(p.sample[1]))
        } else {
            self.seed
        };
        let color = origin.themed(self.tune).rgb();
        let mut p = Ink::new(color, dark);
        if let Some(scheme) = sample
            && self.tune.tone == 0
            && !self.tune.flip
        {
            let [base, _, secondary] = scheme.sample;
            p.tint = blend(p.tint, secondary, if dark { 12 } else { 6 });
            p.bg = blend(p.bg, base, if dark { 26 } else { 1 });
        }
        let amt = self.tune.contrast.unsigned_abs().min(100) as u32;
        if self.tune.contrast >= 0 {
            p.ink = blend(p.ink, if dark { 0xffffff } else { 0x000000 }, amt);
            p.sub = blend(p.sub, p.ink, amt * 55 / 100);
            p.border = blend(p.border, p.ink, amt / 3);
            p.bg = blend(p.bg, if dark { 0 } else { 0xdce2ec }, amt * 2 / 3);
            p.tint = blend(p.tint, p.accent, amt / 10);
        } else {
            p.ink = blend(p.ink, p.card, amt / 5);
            p.sub = blend(p.sub, p.card, amt / 10);
            p.border = blend(p.border, p.card, amt / 2);
            p.bg = blend(p.bg, p.card, amt / 2);
            p.tint = blend(p.tint, p.card, amt / 4);
        }
        p
    }
}
