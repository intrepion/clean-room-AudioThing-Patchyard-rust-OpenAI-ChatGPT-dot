//! Deterministic, dependency-free generated fixtures; only abstract signals.
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{Cable, ModuleKind, NodeId, Port, Rack, RackError},
};
fn edge(a: NodeId, out: u8, b: NodeId, input: u8) -> Cable {
    Cable {
        source: Port {
            node: a,
            index: out,
        },
        destination: Port {
            node: b,
            index: input,
        },
    }
}
fn next(seed: &mut u64) -> u64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *seed
}
#[test]
fn every_module_is_finite_bounded_and_partition_independent() {
    for &kind in ModuleKind::ALL {
        // Output modules have no output ports; connect a source directly to them.
        for rate in [8000, 48000, 384000] {
            let mut rack = Rack::default();
            let source = rack.add(ModuleKind::StereoInput).unwrap();
            let node = rack.add(kind).unwrap();
            let descriptor = kind.descriptor();
            for input in 0..descriptor.inputs {
                rack.connect(edge(source, input % 2, node, input)).unwrap();
            }
            if descriptor.outputs > 0 {
                let out = rack.add(ModuleKind::StereoOutput).unwrap();
                for channel in 0..descriptor.outputs.min(2) {
                    rack.connect(edge(node, channel, out, channel)).unwrap();
                }
            }
            let mut a = RenderPlan::compile(&rack, rate)
                .unwrap_or_else(|error| panic!("{kind:?} {rate}: {error:?}"));
            let mut b = a.clone();
            assert!(a.set_monitor(0.17) && b.set_monitor(0.17));
            let mut whole = [[0.0; 2]; 257];
            let mut split = whole;
            a.render_stereo(&mut whole);
            for block in split.chunks_mut(19) {
                b.render_stereo(block);
            }
            assert_eq!(whole, split, "{kind:?} {rate}");
            let mut random = 5;
            for i in 0..128 {
                let sample = (next(&mut random) >> 40) as f32 / (1 << 23) as f32 - 1.0;
                let inputs = if i % 17 == 0 {
                    [f32::NAN, f32::INFINITY]
                } else {
                    [sample, -sample]
                };
                let x = a.sample_stereo_input(inputs);
                let y = b.sample_stereo_input(inputs);
                assert_eq!(x, y, "{kind:?} {rate}");
                assert!(
                    x.iter().all(|v| v.is_finite() && v.abs() <= 0.17),
                    "{kind:?} {rate}"
                );
            }
        }
    }
}
#[test]
fn generated_cable_batches_match_serial_graphs_and_never_partially_commit() {
    let mut seed = 3241;
    for _ in 0..40 {
        let mut a = Rack::default();
        let ids: Vec<_> = (0..24).map(|_| a.add(ModuleKind::Mixer).unwrap()).collect();
        let mut b = a.clone();
        let mut edges = Vec::new();
        for to in 1..ids.len() {
            for input in 0..4 {
                let index = next(&mut seed) as usize % to;
                let gain = (next(&mut seed) % 4001) as f64 / 1000.0 - 2.0;
                edges.push((edge(ids[index], 0, ids[to], input), gain));
            }
        }
        a.connect_batch(&edges).unwrap();
        for (c, g) in &edges {
            b.connect(*c).unwrap();
            b.set_cable_gain(*c, *g).unwrap();
        }
        assert_eq!(a.order(), b.order());
        let previous = a.cables().map(|c| (c, a.cable_gain(c))).collect::<Vec<_>>();
        assert_eq!(
            a.connect_batch(&[(edge(ids[0], 0, ids[1], 0), 1.0)]),
            Err(RackError::DuplicateCable)
        );
        assert!(
            a.connect_batch(&[(edge(ids[0], 0, ids[0], 0), 1.0)])
                .is_err()
        );
        assert_eq!(
            a.cables().map(|c| (c, a.cable_gain(c))).collect::<Vec<_>>(),
            previous
        );
        let mut x = RenderPlan::compile(&a, 48000).unwrap();
        let mut y = RenderPlan::compile(&b, 48000).unwrap();
        assert_eq!(x.sample_stereo(), y.sample_stereo());
    }
}

#[test]
fn wrong_kind_and_unknown_node_controls_leave_the_plan_unchanged() {
    use signalweft_dsp::{
        control::AdsrSettings,
        dynamics::CompressorSettings,
        midi::{MidiEvent, MpeZone, NoteId, VoiceModulation},
        sequencer::{ArpMode, StepOrder},
        tuning::Tuning,
        utility::MathMode,
    };
    let mut rack = Rack::default();
    let wrong = rack.add(ModuleKind::Through).unwrap();
    let osc = rack.add(ModuleKind::Sine).unwrap();
    let out = rack.add(ModuleKind::StereoOutput).unwrap();
    rack.connect(edge(osc, 0, out, 0)).unwrap();
    let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
    assert!(plan.set_monitor(0.1));
    let mut reference = plan.clone();
    let unknown = NodeId::from_raw(9999).unwrap();
    for id in [wrong, unknown] {
        let key = NoteId {
            channel: 0,
            note: 69,
        };
        assert!(!plan.set_gain(id, 0.5));
        assert!(!plan.set_frequency(id, 330.0));
        assert!(!plan.set_constant(id, 0.2));
        assert!(!plan.set_stereo_width(id, 1.0));
        assert!(!plan.set_stereo_matrix(id, 24, 1.0));
        assert!(!plan.set_random_control(id, 28, 2.0));
        assert!(!plan.set_segment_envelope(id, 32, 2.0));
        assert!(!plan.set_adsr_control(id, 43, 0.5));
        assert!(!plan.set_detector_control(id, 59, 0.1));
        assert!(!plan.smooth_control(id, 59, 0.1));
        assert!(!plan.smooth_control(id, 43, 0.5));
        assert!(!plan.smooth_control(id, 32, 2.0));
        assert!(!plan.smooth_control(id, 28, 2.0));
        assert!(!plan.smooth_control(id, 24, 1.0));
        assert!(!plan.set_wave_morph(id, 0.5));
        assert!(!plan.set_partials(id, 8.0));
        assert!(!plan.set_sub_octaves(id, 2.0));
        assert!(!plan.set_reset_phase(id, 0.25));
        assert!(!plan.set_unison_control(id, 22, 3.0));
        assert!(!plan.smooth_control(id, 22, 3.0));
        assert!(!plan.smooth_control(id, 21, 0.25));
        assert!(!plan.smooth_control(id, 20, 2.0));
        assert!(!plan.smooth_control(id, 16, 8.0));
        assert!(!plan.set_fm_depth(id, 100.0));
        assert!(!plan.set_phase_control(id, 14, 0.25));
        assert!(!plan.smooth_control(id, 12, 0.5));
        assert!(!plan.smooth_control(id, 13, 100.0));
        assert!(!plan.smooth_control(id, 14, 0.25));
        assert!(!plan.smooth_control(id, 0, 220.0));
        assert!(!plan.set_sweep_control(id, 8, 100.0));
        assert!(!plan.sync_lfo(id, 1, 1));
        assert!(!plan.set_lfo(id, 2.0, 0.5));
        assert!(!plan.set_adsr(id, AdsrSettings::default()));
        assert!(!plan.set_trigger_duration(id, 0.01));
        assert!(!plan.set_follower(id, 0.01, 0.1));
        assert!(!plan.set_slew(id, 0.01, 0.1));
        assert!(!plan.set_attenuverter(id, 0.5, 0.0));
        assert!(!plan.set_quantizer(id, 12, 0.0));
        assert!(!plan.set_vca_level(id, 0.5));
        assert!(!plan.set_filter_cutoff(id, 1000.0));
        assert!(!plan.set_filter_resonance(id, 1.0));
        assert!(!plan.set_mixer_channel(id, 0, 0.5, 0.0));
        assert!(!plan.set_delay(id, 0.1, 0.5));
        assert!(!plan.set_stereo_delay(id, 0, 0.1, 0.5));
        assert!(!plan.set_delay_feedback(id, 0, 0.1, 0.5));
        assert!(!plan.set_chorus(id, 1.0, 0.5, 0.5));
        assert!(!plan.set_flanger(id, 1.0, 0.5, 0.1, 0.5));
        assert!(!plan.set_phaser(id, 1.0, 0.5, 0.5));
        assert!(!plan.set_shaper(id, 1.0, 0.5));
        assert!(!plan.set_shaper_control(id, 17, 1.0));
        assert!(!plan.smooth_control(id, 17, 1.0));
        assert!(!plan.set_crusher(id, 8, 1, 0.5));
        assert!(!plan.set_ring_mod(id, 0.5, false));
        assert!(!plan.set_dc_cutoff(id, 10.0));
        assert!(!plan.set_math(id, MathMode::Add));
        assert!(!plan.set_compressor(id, CompressorSettings::default()));
        assert!(!plan.set_limiter(id, 0.5, 0.1));
        assert!(!plan.set_equalizer(id, 100.0, 2000.0, [1.0; 3]));
        assert!(!plan.set_reverb(id, 0.5, 0.5, 0.5));
        assert!(!plan.set_reverb_diffusion(id, 0.5));
        assert!(!plan.freeze_reverb(id, true));
        assert!(!plan.set_granular(id, 0.1, 1.0, 0.5));
        assert!(!plan.freeze_granular(id, true));
        assert!(!plan.set_clock_division(id, 1, 1));
        assert!(!plan.set_gate_pattern(id, 4, 1, 0.5));
        assert!(!plan.set_pitch_pattern(id, &[0.0], 1, 0.5));
        assert!(!plan.set_step_probability(id, 0, 50));
        assert!(!plan.set_step_order(id, StepOrder::Forward, 1));
        assert!(!plan.set_euclidean(id, 4, 2, 0, 0.5));
        assert!(!plan.set_arpeggiator(id, &[0.0], 1, ArpMode::Up, 0.5));
        assert!(!plan.save_pattern(id, 0));
        assert!(!plan.recall_pattern(id, 0));
        assert!(!plan.clear_pattern(id, 0));
        assert!(!plan.pattern_occupied(id, 0));
        assert!(!plan.set_midi_channel(id, 0));
        assert!(!plan.midi_event(id, MidiEvent::NoteOn { key, velocity: 100 }));
        assert!(!plan.silence_midi_channel(id, 0));
        assert!(!plan.silence_midi_channel(id, 16));
        assert!(!plan.set_poly_voices(id, 4));
        assert_eq!(plan.active_voices(id), None);
        assert!(!plan.set_voice_modulation(id, key, VoiceModulation::default()));
        assert!(!plan.set_poly_behavior(id, 0.01, 0.1, true));
        assert!(!plan.set_poly_expression(id, 0.5, 0.5));
        assert!(!plan.set_midi_bend_range(id, 0, 2.0));
        assert!(!plan.set_mpe_zone(id, MpeZone::Off));
        assert!(!plan.set_midi_tuning(id, Tuning::default()));
        assert!(!plan.set_noise_seed(id, 123));
        assert!(!plan.set_pulse_width(id, 0.25));
        assert!(!plan.set_muted(id, true));
    }
    assert!(!plan.reset_io_state());
    for _ in 0..1024 {
        assert_eq!(plan.sample_stereo(), reference.sample_stereo());
    }
}

#[test]
fn independent_dual_envelopes_match_two_single_envelopes() {
    let mut rack = Rack::default();
    let input = rack.add(ModuleKind::StereoInput).unwrap();
    let dual = rack.add(ModuleKind::DualEnvelope).unwrap();
    let out = rack.add(ModuleKind::StereoOutput).unwrap();
    assert!(!ModuleKind::DualEnvelope.stereo_inputs());
    assert!(!ModuleKind::DualEnvelope.stereo_outputs());
    for port in 0..2_u8 {
        rack.connect(edge(input, port, dual, port)).unwrap();
        rack.connect(edge(dual, port, out, port)).unwrap();
    }
    let mut singles = Rack::default();
    let src = singles.add(ModuleKind::StereoInput).unwrap();
    let a = singles.add(ModuleKind::Adsr).unwrap();
    let b = singles.add(ModuleKind::Adsr).unwrap();
    let dst = singles.add(ModuleKind::StereoOutput).unwrap();
    for (port, id) in [(0, a), (1, b)] {
        singles.connect(edge(src, port, id, 0)).unwrap();
        singles.connect(edge(id, 0, dst, port)).unwrap();
    }
    let mut paired = RenderPlan::compile(&rack, 48000).unwrap();
    let mut independent = RenderPlan::compile(&singles, 48000).unwrap();
    assert!(paired.set_monitor(0.1) && independent.set_monitor(0.1));
    for (id, offset, curve, attack, sustain) in [(a, 0, 0.0, 0.001, 0.2), (b, 6, 1.0, 0.003, 0.8)] {
        for (param, value) in [
            (43, curve),
            (44, curve),
            (45, attack),
            (46, 0.005),
            (47, sustain),
            (48, 0.002),
        ] {
            assert!(paired.set_adsr_control(dual, param + offset, value));
            assert!(independent.set_adsr_control(id, param, value));
        }
    }
    assert!(!independent.set_adsr_control(a, 49, 0.5));
    assert!(!paired.set_adsr_control(dual, 59, 0.5));
    for i in 0..4096 {
        let gates = [f32::from(i % 751 < 307), f32::from(i % 437 < 283)];
        assert_eq!(
            paired.sample_stereo_input(gates),
            independent.sample_stereo_input(gates)
        );
    }
}
