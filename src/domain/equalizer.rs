//! A device can remember a correction and a listening curve independently.
//! Keep the original tuning values so that changing sample rate is lossless.
use crate::i18n::tr;
use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_FILTERS: usize = 16;
pub const FREQUENCIES: [u16; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
pub const PRESETS: [(&str, [i8; 10]); 16] = [
    ("原声", [0; 10]),
    ("清澈人声", [0, -1, -2, -2, -1, 1, 2, 2, 1, 1]),
    ("通透明亮", [-1, -1, 0, -1, 0, 0, 1, 2, 3, 2]),
    ("温暖柔和", [1, 2, 2, 1, 1, 0, -1, -2, -2, -1]),
    ("低音增强", [3, 4, 3, 1, 0, 0, 0, 0, 0, 0]),
    ("深沉低音", [6, 4, 1, -1, -1, 0, 0, 1, 0, 0]),
    ("人声突出", [-2, -2, -1, 0, 1, 2, 3, 1, 0, -1]),
    ("女声甜美", [0, -1, -1, 0, 0, 1, 2, 1, -1, 2]),
    ("男声醇厚", [0, 1, 2, 1, 0, -1, 1, 0, -1, -1]),
    ("流行", [2, 2, 0, -1, 0, 1, 2, 1, 2, 1]),
    ("摇滚", [3, 2, 1, -1, -1, 0, 1, 3, 2, 1]),
    ("电子", [4, 3, 1, -1, -1, 0, 1, 2, 3, 2]),
    ("古典", [1, 1, 0, 0, 0, 0, -1, 0, 1, 1]),
    ("爵士", [1, 2, 1, 0, -1, 1, 1, 0, 1, 2]),
    ("夜间聆听", [-3, -2, -1, 0, 1, 1, 0, -1, -2, -3]),
    ("刺耳抑制", [0, 0, 0, 0, 0, 0, -1, -3, -4, -1]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Peak,
    LowShelf,
    HighShelf,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Band {
    pub kind: Kind,
    pub hz: f64,
    pub gain: f64,
    pub q: f64,
}
impl Band {
    pub fn peak(hz: f64, gain: f64) -> Self {
        Self {
            kind: Kind::Peak,
            hz,
            gain,
            q: 1.41,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Curve {
    pub bands: Vec<Band>,
    pub preamp: f64,
}
impl Default for Curve {
    fn default() -> Self {
        Self::preset(0)
    }
}
impl Curve {
    pub fn preset(id: usize) -> Self {
        Self {
            preamp: 0.,
            bands: FREQUENCIES
                .into_iter()
                .zip(PRESETS[id].1)
                .map(|(f, g)| Band::peak(f.into(), g.into()))
                .collect(),
        }
    }
    pub fn preset_id(&self) -> Option<usize> {
        (0..PRESETS.len()).find(|id| self == &Self::preset(*id))
    }
    pub fn valid(&self, correction: bool) -> bool {
        let limit = if correction { 24. } else { 12. };
        (1..=MAX_FILTERS).contains(&self.bands.len())
            && (if correction { -40. } else { -24. }..=12.).contains(&self.preamp)
            && self.bands.iter().all(|b| {
                (20.0..=20000.).contains(&b.hz)
                    && (0.1..=18.).contains(&b.q)
                    && b.gain.abs() <= limit
            })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chain {
    pub enabled: bool,
    pub personal: Curve,
    pub headphone: Option<String>,
    pub automatic: bool,
    pub limiter: bool,
}
impl Default for Chain {
    fn default() -> Self {
        Self {
            enabled: false,
            personal: Curve::default(),
            headphone: None,
            automatic: true,
            limiter: true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Session {
    pub current: Chain,
    pub device: Option<String>,
    pub recent: Vec<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Equalizer {
    pub session: Session,
    pub saved: BTreeMap<String, Curve>,
    pub headphones: BTreeMap<String, Curve>,
    pub bindings: BTreeMap<String, Chain>,
}

pub fn valid_name(n: &str) -> bool {
    !n.is_empty() && n.trim() == n && n.chars().count() <= 80 && !n.chars().any(char::is_control)
}
fn valid_device(n: &str) -> bool {
    !n.trim().is_empty() && n.len() <= 2048 && !n.chars().any(char::is_control)
}

impl Equalizer {
    pub fn validate(&self) -> Result<()> {
        let valid_chain = |v: &Chain| {
            v.personal.valid(false)
                && v.headphone
                    .as_ref()
                    .is_none_or(|n| self.headphones.contains_key(n))
        };
        ensure!(
            self.saved.len() <= 256
                && self.headphones.len() <= 2048
                && self.bindings.len() <= 128
                && self
                    .saved
                    .iter()
                    .all(|(n, c)| valid_name(n) && c.valid(false))
                && self
                    .headphones
                    .iter()
                    .all(|(n, c)| valid_name(n) && c.valid(true))
                && self
                    .bindings
                    .iter()
                    .all(|(n, c)| valid_device(n) && valid_chain(c))
                && self.session.device.as_deref().is_none_or(valid_device)
                && valid_chain(&self.session.current)
                && self.session.recent.len() <= 6
                && self
                    .session
                    .recent
                    .iter()
                    .all(|n| self.headphones.contains_key(n)),
            tr("请检查均衡器参数、名称和预设数量")
        );
        Ok(())
    }

    /// Use exactly the same routing in the audio worker and the controls.
    /// An unidentified device may be tuned manually but must never acquire a
    /// persistent binding from an adapter with the same display name.
    pub fn chain_for(&self, device: Option<&str>) -> Option<&Chain> {
        if self.session.device.as_deref() == device {
            Some(&self.session.current)
        } else if let Some(c) = device.and_then(|d| self.bindings.get(d)) {
            Some(c)
        } else if self.session.device.is_none() && self.bindings.is_empty() {
            Some(&self.session.current)
        } else {
            None
        }
    }
    pub fn route(&mut self, device: Option<String>, changed: bool) {
        if self.session.device == device && !(changed && device.is_none()) {
            return;
        }
        let next = if changed && device.is_none() {
            Chain::default()
        } else {
            self.chain_for(device.as_deref())
                .cloned()
                .unwrap_or_default()
        };
        self.session.current = next;
        self.session.device = device;
    }
    pub fn remember(&mut self) {
        if let Some(n) = &self.session.device
            && let Some(bound) = self.bindings.get_mut(n)
        {
            bound.clone_from(&self.session.current)
        }
    }
    pub fn toggle_binding(&mut self) {
        if let Some(key) = &self.session.device
            && self.bindings.remove(key).is_none()
        {
            self.bindings
                .insert(key.clone(), self.session.current.clone());
        }
    }
    pub fn choose(&mut self, n: Option<String>) {
        if let Some(name) = &n {
            self.session.recent.retain(|x| x != name);
            self.session.recent.insert(0, name.clone());
            self.session.recent.truncate(6);
            self.session.current.enabled = true;
        }
        self.session.current.headphone = n;
    }
    pub fn forget_headphone(&mut self, n: &str) {
        self.headphones.remove(n);
        self.session.recent.retain(|name| name != n);
        for v in self
            .bindings
            .values_mut()
            .chain(std::iter::once(&mut self.session.current))
        {
            if v.headphone.as_deref() == Some(n) {
                v.headphone = None
            }
        }
    }
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    format: String,
    pub name: String,
    pub correction: bool,
    pub curve: Curve,
}
impl Preset {
    const FORMAT: &'static str = "waveleaf.eq/1";
    pub fn new(name: String, correction: bool, curve: Curve) -> Self {
        Self {
            format: Self::FORMAT.to_owned(),
            name,
            correction,
            curve,
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.format == Self::FORMAT
                && valid_name(&self.name)
                && self.curve.valid(self.correction),
            tr("音效预设格式或参数无效")
        );
        Ok(())
    }
    pub fn read(path: &std::path::Path) -> Result<Self> {
        use std::io::Read;
        let error = tr("音效预设格式或参数无效");
        let file = std::fs::File::open(path)?;
        ensure!(file.metadata()?.is_file(), error);
        let mut raw = String::new();
        file.take(65537).read_to_string(&mut raw)?;
        ensure!(raw.len() <= 65536, error);
        let text = raw.trim_start_matches('\u{feff}').trim();
        let n = if path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("txt"))
        {
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let name = stem
                .trim_end_matches("ParametricEQ")
                .trim_end_matches([' ', '_', '-']);
            Self::new(
                if name.is_empty() { stem } else { name }.trim().to_owned(),
                true,
                auto_eq(text)?,
            )
        } else {
            serde_json::from_str(text).map_err(|_| anyhow::anyhow!(error))?
        };
        n.validate()?;
        Ok(n)
    }
    pub fn write(&self, path: &std::path::Path) -> Result<()> {
        self.validate()?;
        crate::storage::files::save_file(path, |f| Ok(serde_json::to_writer_pretty(f, self)?))
    }
}

fn auto_eq(text: &str) -> Result<Curve> {
    // Only accept the documented AutoEq ParametricEQ.txt grammar. Silently
    // dropping an unknown active filter can invalidate the safe preamp.
    let err = tr("请使用 AutoEq 的 ParametricEQ.txt 参数文件");
    let mut bands = Vec::new();
    let mut preamp = None;
    for line in text
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
    {
        let words = line.split_whitespace().collect::<Vec<_>>();
        let number = |s: &str| s.parse::<f64>().map_err(|_| anyhow::anyhow!(err));
        match words.as_slice() {
            ["Preamp:", value, "dB"] if preamp.is_none() => preamp = Some(number(value)?),
            ["Filter", _, "OFF", ..] => continue,
            [
                "Filter",
                index,
                "ON",
                shape,
                "Fc",
                freq,
                "Hz",
                "Gain",
                gain,
                "dB",
                "Q",
                q,
            ] if index
                .strip_suffix(':')
                .is_some_and(|n| n.parse::<usize>().is_ok()) =>
            {
                let kind = match *shape {
                    "PK" => Kind::Peak,
                    "LSC" => Kind::LowShelf,
                    "HSC" => Kind::HighShelf,
                    _ => bail!(err),
                };
                ensure!(bands.len() < MAX_FILTERS, err);
                bands.push(Band {
                    kind,
                    hz: number(freq)?,
                    gain: number(gain)?,
                    q: number(q)?,
                });
            }
            _ => bail!(err),
        }
    }
    let c = Curve {
        bands,
        preamp: preamp.ok_or_else(|| anyhow::anyhow!(err))?,
    };
    ensure!(c.valid(true), tr("音效预设格式或参数无效"));
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_studio_curves_have_distinct_signatures_and_safe_controls() {
        for id in 0..PRESETS.len() {
            let c = Curve::preset(id);
            assert!(c.valid(false));
            assert_eq!(c.preset_id(), Some(id));
        }
    }
    #[test]
    fn speaker_switch_preserves_bound_headphone_and_personal_tone() -> Result<()> {
        let mut e = Equalizer::default();
        e.headphones.insert("A2".into(), Curve::preset(2));
        e.route(Some("headset".into()), false);
        e.choose(Some("A2".into()));
        e.toggle_binding();
        e.session.current.personal = Curve::preset(1);
        e.remember();
        e.route(Some("speaker".into()), true);
        assert_eq!(e.session.current, Chain::default());
        e.route(Some("headset".into()), true);
        assert_eq!(e.session.current.headphone.as_deref(), Some("A2"));
        assert_eq!(e.session.current.personal, Curve::preset(1));
        e.route(None, true);
        assert_eq!(e.session.current, Chain::default());
        e.toggle_binding();
        assert_eq!(e.bindings.len(), 1);
        e.forget_headphone("A2");
        e.validate()?;
        e.route(Some("headset".into()), true);
        assert_eq!(e.session.current.headphone, None);
        assert_eq!(e.session.current.personal, Curve::preset(1));
        Ok(())
    }
    #[test]
    fn rejects_unsupported_or_oversize_profiles_before_applying() -> Result<()> {
        let t = tempfile::tempdir()?;
        let p = t.path().join("Model A ParametricEQ.txt");
        let auto = "\u{feff}Preamp: -4.2 dB\r\nFilter 1: ON LSC Fc 105 Hz Gain 3.5 dB Q 0.70\nFilter 2: OFF None\nFilter 3: ON PK Fc 250 Hz Gain -2 dB Q 2.1\nFilter 4: ON HSC Fc 8400 Hz Gain 1.2 dB Q 0.71";
        std::fs::write(&p, auto)?;
        let f = Preset::read(&p)?;
        assert!(f.correction);
        assert_eq!(f.curve.bands.len(), 3);
        assert_eq!(f.curve.bands[0].kind, Kind::LowShelf);
        assert_eq!(f.curve.preamp, -4.2);
        assert_eq!(f.name, "Model A");
        let dst = t.path().join("preset.json");
        f.write(&dst)?;
        assert_eq!(f.curve, Preset::read(&dst)?.curve);
        for bad in [
            auto.replace("PK", "LP"),
            auto.replace("4.2", "NaN"),
            auto.replace("2.1", "0.01"),
            auto.replace("8400", "40001"),
            auto.repeat(7),
            " ".repeat(65537),
        ] {
            std::fs::write(&p, bad)?;
            assert!(Preset::read(&p).is_err());
        }
        Ok(())
    }
}
