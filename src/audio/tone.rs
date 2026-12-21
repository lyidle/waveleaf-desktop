//! Build normalized biquad sections on the command worker. The audio thread
//! only touches a bounded mailbox, two preallocated banks and its source.
//! Filter shapes follow https://www.w3.org/TR/audio-eq-cookbook/.
use crate::domain::equalizer::{Band, Chain, Curve, Equalizer, Kind, MAX_FILTERS};
use crossbeam_queue::ArrayQueue;
use rodio::{Source, source::SeekError};
use std::{f64::consts::TAU, sync::Arc, time::Duration};

const MAX: usize = 2 * MAX_FILTERS;
type Updates = Arc<ArrayQueue<Program>>;

#[derive(Clone, Copy, Default, PartialEq)]
struct Section {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}
impl Section {
    fn new(b: Band, rate: f64) -> Self {
        let a = 10.0f64.powf(b.gain / 40.);
        let (s, c) = (TAU * b.hz / rate).sin_cos();
        let alpha = s / (2. * b.q);
        let plus = a + 1.;
        let minus = a - 1.;
        let beta = 2. * a.sqrt() * alpha;
        let (b0, b1, b2, a0, a1, a2) = match b.kind {
            Kind::Peak => (
                1. + alpha * a,
                -2. * c,
                1. - alpha * a,
                1. + alpha / a,
                -2. * c,
                1. - alpha / a,
            ),
            Kind::LowShelf => (
                a * (plus - minus * c + beta),
                2. * a * (minus - plus * c),
                a * (plus - minus * c - beta),
                plus + minus * c + beta,
                -2. * (minus + plus * c),
                plus + minus * c - beta,
            ),
            Kind::HighShelf => (
                a * (plus + minus * c + beta),
                -2. * a * (minus + plus * c),
                a * (plus + minus * c - beta),
                plus - minus * c + beta,
                2. * (minus - plus * c),
                plus - minus * c - beta,
            ),
        };
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }
    #[inline]
    fn filter(&self, v: f64, state: &mut [f64; 2]) -> f64 {
        let y = self.b0 * v + state[0];
        state[0] = self.b1 * v - self.a1 * y + state[1];
        state[1] = self.b2 * v - self.a2 * y;
        y
    }
    // Rotate H(z) by one sample. The numerator and denominator now need
    // just one sin/cos pair shared by every section in the cascade.
    fn power(&self, s: f64, c: f64) -> f64 {
        let norm = |a: f64, b: f64| a * a + b * b;
        norm(self.b1 + (self.b0 + self.b2) * c, (self.b0 - self.b2) * s)
            / norm(self.a1 + (1. + self.a2) * c, (1. - self.a2) * s)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Program {
    filters: [Section; MAX],
    count: usize,
    scale: f64,
    limit: bool,
}
impl Default for Program {
    fn default() -> Self {
        Self {
            filters: [Section::default(); MAX],
            count: 0,
            scale: 1.,
            limit: false,
        }
    }
}
impl Program {
    pub fn calculate(chain: &Chain, correction: Option<&Curve>, rate: u32) -> Self {
        let mut p = Self::default();
        if !chain.enabled || rate == 0 {
            return p;
        }
        let rate = rate as f64;
        let bands = correction
            .into_iter()
            .chain(Some(&chain.personal))
            .flat_map(|c| c.bands.iter())
            .filter(|b| b.gain != 0. && b.hz < rate * 0.4999);
        for (index, b) in bands.clone().take(MAX).enumerate() {
            p.filters[index] = Section::new(*b, rate);
            p.count += 1;
        }
        let mut pre = chain.personal.preamp + correction.map_or(0., |c| c.preamp);
        if p.count == 0 && pre == 0. {
            return p;
        }
        if chain.automatic {
            // Include exact center frequencies so very narrow bells and
            // near-Nyquist shelves cannot slip between logarithmic samples.
            let step = (rate / 2.).powf(1. / 640.);
            let mut f = 1.;
            let mut peak = p.response(0.).max(p.response(TAU * 0.5));
            for _ in 0..640 {
                peak = peak.max(p.response(TAU * f / rate));
                f *= step;
            }
            for b in bands {
                peak = peak.max(p.response(TAU * b.hz / rate))
            }
            pre = pre.min(-peak.max(0.) - 0.25);
        }
        p.scale = 10f64.powf(pre / 20.);
        p.limit = chain.limiter;
        p
    }
    fn response(&self, angle: f64) -> f64 {
        let (s, c) = angle.sin_cos();
        let mut gain = 1.;
        for section in &self.filters[..self.count] {
            gain *= section.power(s, c);
        }
        10. * gain.log10()
    }
    pub fn response_db(&self, hz: f64, rate: u32) -> f64 {
        self.response(TAU * hz.min(rate as f64 / 2.) / (rate.max(1) as f64))
    }
    pub fn preamp_db(&self) -> f64 {
        20. * self.scale.log10()
    }
}

type History = [[f64; 2]; MAX];
struct Bank {
    program: Program,
    delay: Vec<History>,
}
impl Bank {
    fn new(program: Program, channels: usize) -> Self {
        Self {
            program,
            delay: vec![[[0.; 2]; MAX]; channels],
        }
    }
    fn reset(&mut self) {
        self.delay.fill([[0.; 2]; MAX]);
    }
    #[inline]
    fn sample(&mut self, ch: usize, input: f32) -> f32 {
        let p = &self.program;
        if p.count == 0 && p.scale == 1. && !p.limit {
            return input;
        }
        let mut v = input as f64 * p.scale;
        let memory = &mut self.delay[ch];
        for (section, state) in p.filters[..p.count].iter().zip(memory.iter_mut()) {
            v = section.filter(v, state)
        }
        if !v.is_finite() {
            memory.fill([0.; 2]);
            return 0.;
        }
        // Unit slope at the knee, bounded output, no lookahead or latency.
        if p.limit && v.abs() > 0.95 {
            let over = v.abs() - 0.95;
            v = v.signum() * (1. - 0.0025 / (0.05 + over));
        }
        v as f32
    }
}

struct Stream {
    rate: u32,
    key: Option<String>,
    program: Program,
    updates: Updates,
}

#[derive(Default)]
pub(super) struct Controller {
    settings: Arc<Equalizer>,
    compare: bool,
    stream: Option<Stream>,
}

impl Controller {
    fn target(&self, key: Option<&str>, rate: u32) -> Program {
        let eq = &self.settings;
        if self.compare {
            return Program::default();
        }
        let Some(chain) = eq.chain_for(key) else {
            return Program::default();
        };
        let correction = chain.headphone.as_ref().and_then(|n| eq.headphones.get(n));
        Program::calculate(chain, correction, rate)
    }
    pub(super) fn end_compare(&mut self) {
        self.change(self.settings.clone(), false)
    }
    pub(super) fn change(&mut self, settings: Arc<Equalizer>, compare: bool) {
        self.settings = settings;
        self.compare = compare;
        if let Some(mut stream) = self.stream.take() {
            let next = self.target(stream.key.as_deref(), stream.rate);
            if next != stream.program {
                stream.program = next;
                stream.updates.force_push(next);
            }
            self.stream = Some(stream);
        }
    }
    pub(super) fn attach<S: Source>(
        &mut self,
        source: S,
        key: Option<String>,
    ) -> impl Source + use<S> {
        let rate = source.sample_rate();
        let program = self.target(key.as_deref(), rate);
        let updates = Arc::new(ArrayQueue::new(1));
        self.stream = Some(Stream {
            rate,
            key,
            program,
            updates: updates.clone(),
        });
        Tuned::new(source, program, updates)
    }
}

struct Tuned<S> {
    source: S,
    channels: usize,
    channel: usize,
    active: Bank,
    pending: Bank,
    updates: Updates,
    fade: usize,
    length: usize,
    tick: u8,
}
impl<S: Source> Tuned<S> {
    fn new(source: S, program: Program, updates: Updates) -> Self {
        let channels = source.channels() as usize;
        let length = ((source.sample_rate() as usize) * 12 / 1000).max(1);
        Self {
            source,
            channels,
            channel: 0,
            active: Bank::new(program, channels),
            pending: Bank::new(Program::default(), channels),
            updates,
            fade: 0,
            length,
            tick: 0,
        }
    }
    fn start_frame(&mut self) {
        if self.fade == 0
            && self.tick == 0
            && let Some(next) = self.updates.pop()
            && self.active.program != next
        {
            self.pending.reset();
            self.pending.program = next;
            self.fade = self.length;
        }
        self.tick = (self.tick + 1) & 31;
    }
}
impl<S: Source> Iterator for Tuned<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let input = self.source.next()?;
        if self.channel == 0 {
            self.start_frame()
        }
        let mut out = self.active.sample(self.channel, input);
        if self.fade > 0 {
            let blend = self.fade as f32 / self.length as f32;
            let new = self.pending.sample(self.channel, input);
            out = out * blend + new * (1. - blend);
        }
        self.channel += 1;
        if self.channel == self.channels {
            self.channel = 0;
            if self.fade > 0 {
                self.fade -= 1;
                if self.fade == 0 {
                    std::mem::swap(&mut self.active, &mut self.pending);
                }
            }
        }
        Some(out)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.source.size_hint()
    }
}
impl<S: Source> Source for Tuned<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.source.current_span_len()
    }
    fn channels(&self) -> u16 {
        self.source.channels()
    }
    fn sample_rate(&self) -> u32 {
        self.source.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.source.total_duration()
    }
    fn try_seek(&mut self, t: Duration) -> Result<(), SeekError> {
        self.source.try_seek(t)?;
        if self.fade != 0 {
            std::mem::swap(&mut self.active, &mut self.pending);
        }
        self.active.reset();
        self.fade = 0;
        self.channel = 0;
        self.tick = 0;
        Ok(())
    }
}
#[cfg(test)]
mod tests;
