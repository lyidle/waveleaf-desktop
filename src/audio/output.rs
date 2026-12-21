use super::*;
use rodio::cpal::{
    self, Device,
    traits::{DeviceTrait, HostTrait},
};

pub(super) const NO_DEVICE: &str = "无法使用音频输出，请检查系统播放设备后重试";
const UNAVAILABLE: &str = "找不到指定的输出设备，请到常规设置中重新选择";

#[derive(Default)]
pub struct Devices {
    pub default: String,
    pub list: Vec<String>,
    pub unique: Vec<String>,
}

fn default_device() -> Option<Device> {
    cpal::default_host().default_output_device()
}

fn name(device: &Device) -> String {
    device.name().unwrap_or_default()
}

fn available() -> Vec<(String, Device)> {
    let mut items = vec![];
    for device in cpal::default_host().output_devices().into_iter().flatten() {
        let label = name(&device);
        if label.is_empty() {
            continue;
        }
        let key = if items.iter().any(|(key, _)| key == &label) {
            unique_label(&label, &items)
        } else {
            label
        };
        items.push((key, device));
    }
    items
}

// Keep the identity of the row the listener actually selected. The backend
// compares OS endpoints. A hot-plug can reorder two equally named adapters
// between displaying the choices, opening a stream and resuming a pause.
#[derive(Default)]
pub(super) struct Routes {
    visible: Vec<(String, Device)>,
    selected: Option<Device>,
}

impl Routes {
    pub fn devices(&mut self, preference: &str) -> Devices {
        self.visible = available();
        if let Some(endpoint) = &self.selected {
            pin_label(&mut self.visible, preference, |d| {
                same_endpoint(endpoint, d)
            });
        }
        let system = default_device();
        let default = system
            .as_ref()
            .map(|d| {
                self.visible
                    .iter()
                    .find(|(_, item)| same_endpoint(d, item))
                    .map(|(label, _)| label.clone())
                    .unwrap_or_else(|| name(d))
            })
            .unwrap_or_default();
        let raw = self
            .visible
            .iter()
            .map(|(_, d)| name(d))
            .collect::<Vec<_>>();
        let unique = self
            .visible
            .iter()
            .zip(&raw)
            .filter(|((label, _), n)| *label == **n && raw.iter().filter(|v| *v == *n).count() == 1)
            .map(|(_, n)| n.clone())
            .collect();
        Devices {
            unique,
            default,
            list: self.visible.iter().map(|(key, _)| key.clone()).collect(),
        }
    }

    pub fn choose(&self, preference: &str) -> Result<Output, &'static str> {
        let pinned = self
            .visible
            .iter()
            .find(|(label, _)| label == preference)
            .map(|(_, d)| d);
        Output::open(preference, pinned)
    }

    pub fn remember(&mut self, preference: &str, output: &Output) {
        self.selected = (!preference.is_empty()).then(|| output.endpoint.clone());
    }

    pub fn resume(&mut self, preference: &str) -> Result<Output, &'static str> {
        let output = Output::open(preference, self.selected.as_ref())?;
        self.remember(preference, &output);
        Ok(output)
    }
}

fn pin_label<T>(items: &mut [(String, T)], label: &str, selected: impl Fn(&T) -> bool) {
    let previous = items.iter().position(|(key, _)| key == label);
    let current = items.iter().position(|(_, item)| selected(item));
    if previous == current {
        return;
    }
    if let Some(index) = previous {
        // If the chosen adapter was unplugged, reserve its label for it.
        items[index].0 = if let Some(i) = current {
            items[i].0.clone()
        } else {
            unique_label(label, items)
        };
    }
    if let Some(index) = current {
        items[index].0 = label.to_owned();
    }
}

fn unique_label<T>(base: &str, items: &[(String, T)]) -> String {
    let mut n = 2;
    loop {
        let proposed = format!("{base} ({n})");
        if !items.iter().any(|(label, _)| *label == proposed) {
            return proposed;
        }
        n += 1;
    }
}

// CPAL's backend devices compare endpoint IDs, unlike their display names.
// This also detects a change between two identical USB audio adapters.
fn same_endpoint(left: &Device, right: &Device) -> bool {
    #[cfg(any(windows, target_os = "macos"))]
    {
        #[cfg(target_os = "macos")]
        use cpal::platform::DeviceInner::CoreAudio as Endpoint;
        #[cfg(windows)]
        use cpal::platform::DeviceInner::Wasapi as Endpoint;
        let (Endpoint(a), Endpoint(b)) = (left.as_inner(), right.as_inner());
        a == b
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        name(left) == name(right)
    }
}

pub(super) struct Output {
    pub sink: OutputStream,
    pub name: String,
    pub muted: Option<bool>,
    unique: bool,
    endpoint: Device,
    lost: Arc<AtomicBool>,
    checked: std::time::Instant,
}

impl Output {
    pub fn key(&self) -> Option<String> {
        self.unique.then(|| self.name.clone())
    }
    pub fn route(&self) -> State {
        State::Route {
            name: self.name.clone(),
            unique: self.unique,
            muted: self.muted,
            rate: self.sink.config().sample_rate(),
            channels: self.sink.config().channel_count(),
            format: self.sink.config().sample_format(),
        }
    }

    fn open(preference: &str, pinned: Option<&Device>) -> Result<Self, &'static str> {
        let choices = available();
        let (label, device) = if preference.is_empty() {
            let device = default_device().ok_or(NO_DEVICE)?;
            (name(&device), device)
        } else {
            // Friendly names are portable only when unique. If this is a new
            // session, require an explicit choice for indistinguishable names
            // instead of playing on a different adapter after a USB reorder.
            let index = if let Some(pin) = pinned {
                choices.iter().position(|(_, d)| same_endpoint(pin, d))
            } else {
                let mut matches = choices
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, d))| name(d) == preference);
                matches
                    .next()
                    .map(|(i, _)| i)
                    .filter(|_| matches.next().is_none())
            }
            .ok_or(UNAVAILABLE)?;
            let (_, device) = choices.get(index).ok_or(UNAVAILABLE)?;
            (preference.to_owned(), device.clone())
        };
        let unique = !label.is_empty()
            && name(&device) == label
            && choices.iter().filter(|(_, d)| name(d) == label).count() == 1;
        let lost = Arc::new(AtomicBool::new(false));
        let callback = lost.clone();
        let mut sink = OutputStreamBuilder::from_device(device.clone())
            .and_then(|d| {
                d.with_error_callback(move |_| callback.store(true, Ordering::Relaxed))
                    .open_stream_or_fallback()
            })
            .map_err(|_| NO_DEVICE)?;
        sink.log_on_drop(false);
        Ok(Self {
            sink,
            lost,
            unique,
            name: label,
            muted: None,
            endpoint: device,
            checked: std::time::Instant::now() - Duration::from_secs(2),
        })
    }

    pub fn disconnected(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    pub fn refresh(&mut self, automatic: bool, force: bool) -> bool {
        if self.disconnected() {
            return true;
        }
        if !force && self.checked.elapsed() < Duration::from_secs(2) {
            return false;
        }
        self.checked = std::time::Instant::now();
        // Follow the default on a worker, without polling when idle/paused.
        let changed =
            automatic && default_device().is_some_and(|d| !same_endpoint(&d, &self.endpoint));
        #[cfg(windows)]
        if !changed && let Ok(Some(session)) = meter::current() {
            self.muted = Some(session.muted);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_adapters_keep_the_chosen_label_or_leave_it_unavailable() {
        let mut choices = [("USB".into(), 20), ("USB (2)".into(), 10)];
        pin_label(&mut choices, "USB", |id| *id == 10);
        assert_eq!(choices, [("USB (2)".into(), 20), ("USB".into(), 10)]);
        let mut remaining = [("USB".into(), 20), ("USB (2)".into(), 30)];
        pin_label(&mut remaining, "USB", |id| *id == 10);
        assert_eq!(remaining, [("USB (3)".into(), 20), ("USB (2)".into(), 30)]);
        let mut alone = [("USB".into(), 10)];
        pin_label(&mut alone, "USB (2)", |id| *id == 10);
        assert_eq!(alone, [("USB (2)".into(), 10)]);
    }
}
