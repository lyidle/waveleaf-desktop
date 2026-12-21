use crate::domain::color::{Hsb, Tuning};
use crate::{domain::config::Config, ui::style::Ink};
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
        Ink::surface(
            crate::domain::tones::Surface::new(self.seed.rgb(), self.tune, self.reference, dark),
            dark,
        )
    }
}
