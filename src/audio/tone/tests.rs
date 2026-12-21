use super::*;
use rodio::buffer::SamplesBuffer;

fn bell() -> Chain {
    Chain {
        enabled: true,
        automatic: false,
        limiter: false,
        personal: Curve {
            preamp: 0.,
            bands: vec![Band::peak(1000., 6.)],
        },
        ..Default::default()
    }
}
#[test]
fn matches_the_measured_center_gain_at_each_source_rate() {
    for rate in [16000, 44100, 48000, 96000, 192000] {
        let tone = Program::calculate(&bell(), None, rate);
        assert!((tone.response_db(1000., rate) - 6.).abs() < 1e-5);
        let mut filter = Bank::new(tone, 2);
        let mut dry = 0.;
        let mut wet = 0.;
        for n in 0..rate / 4 {
            let x = (TAU * 1000. * n as f64 / rate as f64).sin() as f32 * 0.2;
            let y = filter.sample(0, x);
            assert_eq!(filter.sample(1, 0.), 0.);
            if n > rate / 10 {
                dry += x * x;
                wet += y * y;
            }
        }
        assert!((10. * (wet / dry).log10() - 6.).abs() < 0.01);
    }
}
#[test]
fn shelves_are_correct_at_both_edges_and_ignore_ultrasonic_bands() {
    for (kind, low, high) in [(Kind::LowShelf, 6., 0.), (Kind::HighShelf, 0., 6.)] {
        let mut chain = bell();
        chain.personal.bands[0].kind = kind;
        chain.personal.bands.push(Band::peak(16000., 12.));
        let p = Program::calculate(&chain, None, 22050);
        assert_eq!(p.count, 1);
        assert!((p.response_db(0., 22050) - low).abs() < 1e-5);
        assert!((p.response_db(11025., 22050) - high).abs() < 1e-5);
    }
}
#[test]
fn compensation_accounts_for_the_sum_and_respects_negative_preamp() {
    let mut chain = bell();
    chain.automatic = true;
    let mut correction = chain.personal.clone();
    correction.bands[0].q = 18.;
    let p = Program::calculate(&chain, Some(&correction), 48000);
    assert!((p.preamp_db() + 12.25).abs() < 0.001);
    correction.preamp = -23.;
    chain.personal.preamp = -3.;
    let p = Program::calculate(&chain, Some(&correction), 48000);
    assert!((p.preamp_db() + 26.).abs() < 0.001);
}
#[test]
fn bypass_preserves_bits_and_seeks_clear_all_history() {
    let updates = Arc::new(ArrayQueue::new(1));
    let mut input = vec![0., -0., 0.4, -0.8, 1., -1., 0.1, 1.5];
    input.resize(4800, 0.);
    let buf = SamplesBuffer::new(2, 48000, input.clone());
    let mut src = Tuned::new(buf, Program::default(), updates);
    assert_eq!(src.total_duration(), Some(Duration::from_millis(50)));
    for (x, y) in src.by_ref().zip(input) {
        assert_eq!(x.to_bits(), y.to_bits())
    }
    src.try_seek(Duration::ZERO).unwrap();
    src.active.program = Program::calculate(&bell(), None, 48000);
    let _ = src.by_ref().take(8).last();
    src.try_seek(Duration::from_millis(5)).unwrap();
    assert!(src.all(|s| s == 0.));
}
#[test]
fn rapid_changes_are_smoothed_and_only_the_last_target_survives() {
    let mut chain = Chain {
        enabled: true,
        automatic: false,
        ..Default::default()
    };
    let updates = Arc::new(ArrayQueue::new(1));
    let buf = SamplesBuffer::new(2, 48000, vec![0.2; 16000]);
    let mut src = Tuned::new(buf, Program::default(), updates.clone());
    let mut prev = 0.2;
    for n in 0..8000 {
        if n < 4000 && n % 20 == 0 {
            chain.personal.preamp = if n % 40 == 0 { 3. } else { -12. };
            updates.force_push(Program::calculate(&chain, None, 48000));
        }
        let s = src.next().unwrap();
        assert_eq!(s, src.next().unwrap());
        assert!((prev - s).abs() < 0.001);
        prev = s;
    }
    assert!((prev - 0.2 * 10f32.powf(-12. / 20.)).abs() < 1e-5);
}
#[test]
fn limiter_and_device_fallback_handle_an_aggressive_profile() {
    let mut eq = Equalizer::default();
    eq.session.current = bell();
    eq.session.current.limiter = true;
    eq.session.current.personal.preamp = 12.;
    eq.route(Some("Headset".into()), false);
    eq.toggle_binding();
    let mut amp = Controller::default();
    amp.change(Arc::new(eq), false);
    let signal = || SamplesBuffer::new(1, 48000, vec![1.1; 48000]);
    assert!(
        amp.attach(signal(), Some("Headset".into()))
            .all(|v| v.is_finite() && v.abs() <= 1.)
    );
    assert!(
        amp.attach(signal(), Some("Speaker".into()))
            .all(|v| v == 1.1)
    );
}
#[test]
#[ignore = "CPU measurement only, never opens an audio device"]
fn measure_eq_throughput() {
    use std::hint::black_box;
    use std::time::Instant;
    let mut e = Equalizer::default();
    e.session.current.personal = Curve::preset(10);
    for b in &mut e.session.current.personal.bands {
        if b.gain == 0. {
            b.gain = 0.1;
        }
    }
    for filters in [0, 10, 20] {
        e.session.current.enabled = filters > 0;
        if filters > 10 {
            e.headphones
                .insert("QA".into(), e.session.current.personal.clone());
            e.choose(Some("QA".into()));
        }
        let sample = (0..96000)
            .map(|n| ((n / 2) as f32 * 0.17).sin() * 0.1)
            .collect::<Vec<_>>();
        let mut amp = Controller::default();
        amp.change(Arc::new(e.clone()), false);
        let mut source = amp.attach(SamplesBuffer::new(2, 48000, sample), None);
        let start = Instant::now();
        for _ in 0..30 {
            source.try_seek(Duration::ZERO).unwrap();
            let mut sum = 0.;
            for x in source.by_ref() {
                sum += x * x;
            }
            assert!(black_box(sum) > 0.);
        }
        eprintln!(
            "30 seconds of 48kHz stereo, {filters} filters: {:?}",
            start.elapsed()
        );
    }
}
