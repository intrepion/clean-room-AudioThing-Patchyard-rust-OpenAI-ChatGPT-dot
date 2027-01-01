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
        for rate in [8000, 44100, 48000, 96000, 384000] {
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
            let input: Vec<_> = (0..513)
                .map(|i| {
                    let sample = (next(&mut random) >> 40) as f32 / (1 << 23) as f32 - 1.;
                    if i % 17 == 0 {
                        [f32::NAN, f32::INFINITY]
                    } else if i % 29 == 0 {
                        [2., -3.]
                    } else {
                        [sample, if i % 64 < 32 { 0.75 } else { -0.5 }]
                    }
                })
                .collect();
            let mut reference = vec![[0.; 2]; input.len()];
            let mut partitioned = reference.clone();
            assert!(a.render_stereo_input(&input, &mut reference));
            let mut pos = 0;
            for count in [1, 7, 128, 3, 256, 19, 99] {
                let end = (pos + count).min(input.len());
                if end > pos {
                    assert!(b.render_stereo_input(&input[pos..end], &mut partitioned[pos..end]));
                    pos = end;
                }
            }
            assert_eq!(pos, input.len());
            assert_eq!(reference, partitioned, "input block {kind:?} {rate}");
            assert!(
                reference
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && v.abs() <= 0.17),
                "{kind:?} {rate}"
            );
            assert_eq!(a.take_meter(), b.take_meter(), "{kind:?} {rate}");
            assert_eq!(
                a.transport_position(),
                b.transport_position(),
                "{kind:?} {rate}"
            );
            assert_eq!(a.processor_reading().frames, b.processor_reading().frames);
            assert_eq!(a.processor_reading().frames, 770);
        }
    }
}
#[test]
fn input_block_matches_single_frames_and_rejects_invalid_lengths_atomically() {
    let mut rack = Rack::default();
    let input = rack.add(ModuleKind::StereoInput).unwrap();
    let out = rack.add(ModuleKind::StereoOutput).unwrap();
    for channel in 0..2 {
        rack.connect(edge(input, channel, out, channel)).unwrap();
    }
    let mut block = RenderPlan::compile(&rack, 48000).unwrap();
    let mut reference = block.clone();
    assert!(block.set_monitor(0.17) && reference.set_monitor(0.17));
    let samples = [[0.8, -0.5]; 257];
    let mut rendered = [[99.; 2]; 257];
    let before = block.transport_position();
    assert!(!block.render_stereo_input(&samples[..256], &mut rendered));
    assert_eq!(rendered, [[0.; 2]; 257]);
    assert_eq!(block.transport_position(), before);
    assert!(!block.render_stereo_input(&[], &mut []));
    assert!(block.render_stereo_input(&samples, &mut rendered));
    for (i, sample) in samples.iter().enumerate() {
        assert_eq!(rendered[i], reference.sample_stereo_input(*sample));
    }
    assert!(rendered[256][0] > 0.02 && rendered[256][1] < -0.01);
    assert_eq!(block.take_meter(), reference.take_meter());
    assert_eq!(block.processor_reading().frames, 257);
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

#[test]
fn recent_module_control_dispatch_validates_native_plan_targets_and_live_policy() {
    use ModuleKind::*;
    type Setter = fn(&mut RenderPlan, NodeId, u32, f64) -> bool;
    type Control = (u32, f64, bool);
    let cases: &[(ModuleKind, Setter, &[Control])] = &[
        (
            MultiTap,
            RenderPlan::set_multi_tap_control,
            &[
                (120, 25.0, true),
                (121, 0.5, true),
                (122, 50.0, true),
                (123, -0.2, true),
                (124, 75.0, true),
                (125, 0.3, true),
                (126, 100.0, true),
                (127, 0.4, true),
                (128, 0.8, true),
                (129, 145.0, true),
                (130, 1.0, false),
                (131, 2.0, false),
                (132, 4.0, false),
                (133, 5.0, false),
                (134, 6.0, false),
            ],
        ),
        (
            ReverseEcho,
            RenderPlan::set_reverse_control,
            &[
                (135, 200.0, false),
                (136, 3.0, false),
                (137, 0.3, true),
                (138, 0.7, true),
            ],
        ),
        (
            WowFlutter,
            RenderPlan::set_wow_control,
            &[
                (139, 8.0, true),
                (140, 0.7, true),
                (141, 1.0, true),
                (142, 7.0, true),
                (143, 0.3, true),
                (144, 0.8, true),
            ],
        ),
        (
            SpectralFreeze,
            RenderPlan::set_freeze_control,
            &[(145, 80.0, true), (146, 0.8, true)],
        ),
        (
            PitchShift,
            RenderPlan::set_pitch_shift_control,
            &[(147, 7.0, true), (148, 45.0, false), (149, 0.6, true)],
        ),
        (
            MidiMono,
            RenderPlan::set_midi_route_control,
            &[
                (341, 3., false),
                (342, 0., false),
                (343, 2., false),
                (346, 40., false),
                (347, 80., false),
            ],
        ),
        (
            PolySynth,
            RenderPlan::set_midi_route_control,
            &[
                (341, 3., false),
                (342, 0., false),
                (346, 40., false),
                (347, 80., false),
            ],
        ),
        (
            MidiMono,
            RenderPlan::set_midi_tuning_control,
            &[(344, 0.5, false), (345, 19., false)],
        ),
        (
            PolySynth,
            RenderPlan::set_midi_tuning_control,
            &[(344, -0.5, false), (345, 19., false)],
        ),
        (
            SamplePlayer,
            RenderPlan::set_sample_player_control,
            &[
                (580, 1., false),
                (582, -12.5, false),
                (583, 1., false),
                (584, 1., false),
                (585, 250., false),
            ],
        ),
        (
            PolySample,
            RenderPlan::set_poly_sample_control,
            &[
                (581, 1., false),
                (592, 250., false),
                (593, 500., false),
                (594, 2., false),
                (595, -0.3, false),
                (596, 0.8, false),
            ],
        ),
        (
            SampleScrub,
            RenderPlan::set_sample_scrub_control,
            &[
                (586, 0.4, true),
                (587, -0.5, true),
                (588, 0.2, false),
                (589, 0.8, false),
                (590, 0.5, true),
                (591, 1., false),
            ],
        ),
        (
            SampleCloud,
            RenderPlan::set_sample_cloud_control,
            &[
                (597, 24., false),
                (598, 120., false),
                (599, 0.5, true),
                (600, 0.1, false),
                (601, -7., false),
                (602, 0.75, true),
                (603, 123., false),
            ],
        ),
        (
            CoupledStrings,
            RenderPlan::set_coupled_strings_control,
            &[
                (646, 400., false),
                (647, 500., false),
                (648, 1.2, false),
                (649, 0.3, false),
                (650, 0.4, false),
                (651, 1., false),
                (652, 2., false),
                (653, -0.25, false),
            ],
        ),
        (
            StereoLatencyAlign,
            RenderPlan::set_latency_align_control,
            &[(641, 1024., false)],
        ),
        (
            SpectralFlux,
            RenderPlan::set_spectral_flux_control,
            &[(639, 0.2, false), (640, 100., false)],
        ),
        (
            StereoSpectralDelay,
            RenderPlan::set_spectral_delay_control,
            &[
                (630, 500., false),
                (631, 4000., false),
                (632, 2., false),
                (633, 4., false),
                (634, 8., false),
                (635, 0.5, false),
                (636, -0.25, false),
                (637, 0., false),
                (638, 0.5, true),
            ],
        ),
        (
            StereoSpectralShift,
            RenderPlan::set_spectral_shift_control,
            &[(628, -5., false), (629, 0.5, true)],
        ),
        (
            StereoSpectralHold,
            RenderPlan::set_spectral_hold_control,
            &[
                (624, 500., false),
                (625, 2000., false),
                (626, 100., false),
                (627, 0.5, true),
            ],
        ),
        (
            StereoVocoder,
            RenderPlan::set_vocoder_control,
            &[
                (617, 1., false),
                (618, 100., false),
                (619, 5000., false),
                (620, 2., false),
                (621, 10., false),
                (622, 100., false),
                (623, 0.5, true),
            ],
        ),
        (
            StereoSpectralMorph,
            RenderPlan::set_spectral_morph_control,
            &[(614, 0.5, true), (615, 1., false), (616, 0.7, true)],
        ),
        (
            StereoSpectralGate,
            RenderPlan::set_spectral_gate_control,
            &[
                (609, -30., false),
                (610, -40., false),
                (611, 10., false),
                (612, 100., false),
                (613, 0.5, true),
            ],
        ),
        (
            StereoSpectralBand,
            RenderPlan::set_spectral_band_control,
            &[
                (604, 500., false),
                (605, 2000., false),
                (606, 50., false),
                (607, 1., false),
                (608, 0.5, true),
            ],
        ),
        (
            StereoAgc,
            RenderPlan::set_stereo_agc_control,
            &[
                (572, -18., false),
                (573, 6., false),
                (574, 8., false),
                (575, 120., false),
                (576, 10., false),
                (577, 300., false),
                (578, 0.5, true),
                (579, 1., false),
            ],
        ),
        (
            FrequencyWidth,
            RenderPlan::set_frequency_width_control,
            &[
                (568, 500., true),
                (569, 0.2, true),
                (570, 1.7, true),
                (571, 0.8, true),
            ],
        ),
        (
            StereoDcRemoval,
            RenderPlan::set_stereo_dc_removal_control,
            &[
                (564, 5., true),
                (565, 30., true),
                (566, 2., false),
                (567, 0.7, true),
            ],
        ),
        (
            StereoWaveshaper,
            RenderPlan::set_stereo_waveshaper_control,
            &[
                (559, 2., true),
                (560, 0.7, true),
                (561, 0.3, true),
                (562, 3., false),
                (563, 0., false),
            ],
        ),
        (
            StereoDualShelf,
            RenderPlan::set_stereo_dual_shelf_control,
            &[
                (554, 500., true),
                (555, 5000., true),
                (556, 8., true),
                (557, -6., true),
                (558, 0.7, true),
            ],
        ),
        (
            StereoPeakingEq,
            RenderPlan::set_stereo_peaking_eq_control,
            &[
                (550, 1800., true),
                (551, 2., true),
                (552, -8., true),
                (553, 0.8, true),
            ],
        ),
        (
            StereoBandNotch,
            RenderPlan::set_stereo_band_notch_control,
            &[
                (546, 1600., true),
                (547, 2., true),
                (548, 0.6, true),
                (549, 0.8, true),
            ],
        ),
        (
            StereoFlanger,
            RenderPlan::set_stereo_flanger_control,
            &[
                (539, 2., true),
                (540, 3., true),
                (541, 0.7, true),
                (542, 0.25, true),
                (543, -0.6, true),
                (544, 0.8, true),
                (545, 1., false),
            ],
        ),
        (
            StereoPrecedence,
            RenderPlan::set_stereo_precedence_control,
            &[(536, -15., true), (537, 0.8, true), (538, 0.2, true)],
        ),
        (
            RandomWalk,
            RenderPlan::set_random_walk_control,
            &[
                (532, 5., true),
                (533, 0.5, true),
                (534, 0.2, true),
                (535, 42., false),
            ],
        ),
        (
            AhrEnvelope,
            RenderPlan::set_ahr_envelope_control,
            &[
                (526, 0.02, false),
                (527, 0.1, false),
                (528, 0.2, false),
                (529, 2., false),
                (530, 0., false),
                (531, 1., false),
            ],
        ),
        (
            SequentialSwitch,
            RenderPlan::set_sequential_switch_control,
            &[(523, 1., false), (524, 0., false), (525, 2., false)],
        ),
        (
            VoltageSelector,
            RenderPlan::set_voltage_selector_control,
            &[(521, 0.05, true), (522, 0., false)],
        ),
        (
            PulseMeasurement,
            RenderPlan::set_pulse_measurement_control,
            &[(519, 0.1, false), (520, 1., false)],
        ),
        (
            TriggerDelay,
            RenderPlan::set_trigger_delay_control,
            &[(518, 30., false)],
        ),
        (
            TriggerBurst,
            RenderPlan::set_trigger_burst_control,
            &[(515, 7., false), (516, 10., false), (517, 0., false)],
        ),
        (
            StereoPeakRms,
            RenderPlan::set_stereo_peak_rms_control,
            &[
                (511, 2., true),
                (512, 80., true),
                (513, 60., true),
                (514, 2., false),
            ],
        ),
        (
            BipolarLogic,
            RenderPlan::set_bipolar_logic_control,
            &[(508, 2., false), (509, -0.2, true), (510, 0.15, true)],
        ),
        (
            ClockMultiplier,
            RenderPlan::set_clock_multiplier_control,
            &[(506, 4., false), (507, 3., false)],
        ),
        (
            RandomScaleStep,
            RenderPlan::set_random_scale_step_control,
            &[
                (502, 18., false),
                (503, 145., false),
                (504, -12., false),
                (505, 2., false),
            ],
        ),
        (
            DualSampleHold,
            RenderPlan::set_dual_sample_hold_control,
            &[(499, 1., false), (500, 0.2, false), (501, -0.2, false)],
        ),
        (
            StereoCrossfade,
            RenderPlan::set_stereo_crossfade_control,
            &[(497, 0.5, true), (498, 0.5, true)],
        ),
        (
            AsymmetricSlew,
            RenderPlan::set_asymmetric_slew_control,
            &[(494, 0.5, true), (495, 0.2, true), (496, 1., false)],
        ),
        (
            WindowComparator,
            RenderPlan::set_window_comparator_control,
            &[(491, 0.3, true), (492, 0.4, true), (493, 0.1, true)],
        ),
        (
            StereoRmsGate,
            RenderPlan::set_stereo_rms_gate_control,
            &[
                (483, -24., false),
                (484, 8., false),
                (485, 20., false),
                (486, 10., false),
                (487, 70., false),
                (488, 120., false),
                (489, 0.2, true),
                (490, 1., false),
            ],
        ),
        (
            StereoTransientShaper,
            RenderPlan::set_stereo_transient_shaper_control,
            &[
                (477, 0.7, true),
                (478, -0.4, true),
                (479, 0.8, true),
                (480, 2., false),
                (481, 50., false),
                (482, 1., false),
            ],
        ),
        (
            StereoTiltEq,
            RenderPlan::set_stereo_tilt_eq_control,
            &[(474, 1600., true), (475, 12., true), (476, 0.8, true)],
        ),
        (
            StereoFilterMorph,
            RenderPlan::set_stereo_filter_morph_control,
            &[
                (469, 1600., true),
                (470, 1.2, true),
                (471, 0.7, true),
                (472, 0.5, true),
                (473, 0.8, true),
            ],
        ),
        (
            StereoPhaser,
            RenderPlan::set_stereo_phaser_control,
            &[
                (463, 0.6, true),
                (464, 1600., true),
                (465, 1.1, true),
                (466, 0.25, true),
                (467, -0.3, true),
                (468, 0.7, true),
            ],
        ),
        (
            TunedComb,
            RenderPlan::set_tuned_comb_control,
            &[
                (458, 880., true),
                (459, 0.7, true),
                (460, -0.3, true),
                (461, 0.2, true),
                (462, 0.6, true),
            ],
        ),
        (
            StereoTremoloPan,
            RenderPlan::set_stereo_tremolo_pan_control,
            &[
                (452, 1., false),
                (453, 3., true),
                (454, 0.7, true),
                (455, 1., false),
                (456, 3., false),
                (457, 0.25, true),
            ],
        ),
        (
            StereoChorus,
            RenderPlan::set_stereo_chorus_control,
            &[
                (446, 0.6, true),
                (447, 20., true),
                (448, 4., true),
                (449, 0.25, true),
                (450, 0.3, true),
                (451, 0.7, true),
            ],
        ),
        (
            CrossFeedbackDelay,
            RenderPlan::set_cross_feedback_delay_control,
            &[
                (438, 100., false),
                (439, 130., false),
                (440, 0.4, false),
                (441, 0.3, false),
                (442, 0.2, false),
                (443, -0.4, false),
                (444, 0.7, false),
                (445, 1., true),
            ],
        ),
        (
            DuckingStereoDelay,
            RenderPlan::set_ducking_stereo_delay_control,
            &[
                (428, 100., false),
                (429, 130., false),
                (430, 0.4, false),
                (431, 0.3, false),
                (432, 0.6, false),
                (433, -30., false),
                (434, 24., false),
                (435, 0.02, false),
                (436, 0.15, false),
                (437, 1., false),
            ],
        ),
        (
            AnalyticMorph,
            RenderPlan::set_analytic_morph_control,
            &[
                (423, 440., true),
                (424, 1.7, true),
                (425, 0.3, true),
                (426, 0.25, true),
                (427, 0.7, true),
            ],
        ),
        (
            QuadratureOscillator,
            RenderPlan::set_quadrature_control,
            &[(419, 440., false), (420, 0.25, false), (421, 0.8, false)],
        ),
        (
            SubharmonicDivider,
            RenderPlan::set_subharmonic_divider_control,
            &[
                (415, 5., false),
                (416, 0.2, false),
                (417, 0.1, false),
                (418, 0.7, false),
            ],
        ),
        (
            Crusher,
            RenderPlan::set_crusher_control,
            &[
                (409, 4., false),
                (410, 3., false),
                (411, 0.7, false),
                (412, 1., false),
                (413, 42., false),
                (414, 0.5, false),
            ],
        ),
        (
            StereoExciter,
            RenderPlan::set_stereo_exciter_control,
            &[
                (403, 800., false),
                (404, 4., false),
                (405, 0.6, false),
                (406, 0.7, false),
                (407, 0., false),
                (408, 0.5, false),
            ],
        ),
        (
            ModalPercussion,
            RenderPlan::set_modal_percussion_control,
            &[
                (389, 440., false),
                (390, 1.2, false),
                (391, 1.7, false),
                (392, 3.3, false),
                (393, 4.1, false),
                (394, 0.5, false),
                (395, 0.4, false),
                (396, 0.3, false),
                (397, 0.2, false),
                (398, 0.9, false),
                (399, 0.6, false),
                (400, 0.4, false),
                (401, 0.2, false),
                (402, 0.7, false),
            ],
        ),
        (
            DrivenWaveguide,
            RenderPlan::set_driven_waveguide_control,
            &[
                (383, 440., false),
                (384, 0.8, false),
                (385, 0.3, false),
                (386, 4., false),
                (387, 0.7, false),
                (388, 1., false),
                (645, 10., false),
            ],
        ),
        (
            PluckedString,
            RenderPlan::set_plucked_string_control,
            &[
                (378, 440., false),
                (379, 0.7, false),
                (380, 0.3, false),
                (381, 0.5, false),
                (382, 42., false),
                (642, 0.25, false),
                (643, 0.7, false),
                (644, 0.75, false),
            ],
        ),
        (
            StereoDiffusion,
            RenderPlan::set_stereo_diffusion_control,
            &[
                (374, 1.5, false),
                (375, -0.55, false),
                (376, 3., false),
                (377, 0.75, false),
            ],
        ),
        (
            DynamicEq,
            RenderPlan::set_dynamic_eq_control,
            &[
                (367, 2000., false),
                (368, 3., false),
                (369, -30., false),
                (370, 10., false),
                (371, 6., false),
                (372, 0.02, false),
                (373, 0.2, false),
            ],
        ),
        (
            StereoDeEsser,
            RenderPlan::set_stereo_deesser_control,
            &[
                (361, 4000., false),
                (362, -30., false),
                (363, 3., false),
                (364, 0.02, false),
                (365, 0.2, false),
                (366, 18., false),
            ],
        ),
        (
            StereoExpander,
            RenderPlan::set_stereo_expander_control,
            &[
                (354, -20., false),
                (355, 3., false),
                (356, 8., false),
                (357, 0.02, false),
                (358, 0.2, false),
                (359, 50., false),
                (360, 1., false),
            ],
        ),
        (
            Calibration,
            RenderPlan::set_calibration_control,
            &[
                (350, 1., false),
                (351, 440., false),
                (352, 0.2, false),
                (353, 3., false),
            ],
        ),
        (
            MidiOutput,
            RenderPlan::set_midi_output_control,
            &[(348, 2., false), (349, 80., false)],
        ),
        (
            MidiCc,
            RenderPlan::set_midi_cc_control,
            &[
                (337, 2., false),
                (338, 74., false),
                (339, -1., false),
                (340, 1., false),
            ],
        ),
        (
            Cellular,
            RenderPlan::set_cellular_control,
            &[
                (326, 8., false),
                (333, 255., false),
                (334, 3., false),
                (335, 0.1, false),
                (336, 1., false),
            ],
        ),
        (
            PatternSequencer,
            RenderPlan::set_pattern_control,
            &[
                (205, 4., false),
                (206, -0.5, false),
                (221, 0.5, false),
                (229, 0.1, false),
                (237, 0.1, false),
                (245, 3., false),
                (253, 50., false),
                (261, 4., false),
                (262, 42., false),
                (263, 3., false),
                (264, 2., false),
                (265, 3., false),
                (266, 2., false),
                (267, 2., false),
                (268, 2., false),
                (269, 3., false),
                (270, -0.5, false),
                (325, 4., false),
            ],
        ),
        (
            PolySample,
            RenderPlan::set_poly_sample_control,
            &[
                (200, 8., false),
                (201, 0.8, true),
                (202, 8., false),
                (203, 12., true),
                (204, 0.5, true),
            ],
        ),
        (
            SamplePlayer,
            RenderPlan::set_sample_player_control,
            &[
                (194, 1., false),
                (195, 0.25, false),
                (196, 0.75, false),
                (197, 0.2, false),
                (198, 1., false),
                (199, 2., false),
            ],
        ),
        (
            StereoBalance,
            RenderPlan::set_stereo_balance_control,
            &[(191, -0.5, true), (192, 200., true), (193, 1., true)],
        ),
        (
            NoiseGate,
            RenderPlan::set_noise_gate_control,
            &[
                (185, 0.2, true),
                (186, 0.3, true),
                (187, 0.1, false),
                (188, 0.02, false),
                (189, 0.2, false),
                (190, 0.1, true),
            ],
        ),
        (
            MultibandLimiter,
            RenderPlan::set_multiband_limiter_control,
            &[
                (177, 100., true),
                (178, 1500., true),
                (179, 0.5, false),
                (180, 0.6, false),
                (181, 0.7, false),
                (182, 0.8, false),
                (183, 0.2, false),
                (184, 1., false),
            ],
        ),
        (
            StereoCompressor,
            RenderPlan::set_stereo_compressor_control,
            &[
                (171, 0.25, false),
                (172, 2., false),
                (173, 0., false),
                (174, 0., false),
                (175, 1., false),
                (176, 1., false),
            ],
        ),
        (
            Spring,
            RenderPlan::set_spring_control,
            &[
                (166, 0.8, true),
                (167, 0.9, true),
                (168, 0.5, true),
                (169, 0.8, true),
            ],
        ),
        (
            Reverb,
            RenderPlan::set_reverb_control,
            &[
                (157, 0.8, false),
                (158, 0.7, true),
                (159, 0.3, true),
                (160, 2., false),
                (161, 0.5, false),
                (162, 0.8, true),
                (163, 0.7, true),
                (164, 2.5, true),
                (165, 0.4, true),
                (170, 1., true),
            ],
        ),
        (
            Granular,
            RenderPlan::set_granular_control,
            &[
                (152, 30., false),
                (153, 7., true),
                (154, 0.8, true),
                (155, 2., false),
                (156, 1., true),
            ],
        ),
        (
            FrequencyShift,
            RenderPlan::set_frequency_shift_control,
            &[(150, -500.0, true), (151, 0.8, true)],
        ),
        (
            TransientDetector,
            RenderPlan::set_detector_control,
            &[(59, 0.2, true), (60, 80., true), (61, 4., true)],
        ),
        (
            LevelDetector,
            RenderPlan::set_detector_control,
            &[(62, 30., true), (63, 100., true)],
        ),
        (Rectifier, RenderPlan::set_cv_control, &[(64, 2., false)]),
        (
            Comparator,
            RenderPlan::set_cv_control,
            &[(65, 0.3, true), (66, 0.2, true)],
        ),
        (
            Ladder,
            RenderPlan::set_ladder_control,
            &[(67, 1000., true), (68, 2., true), (69, 1., false)],
        ),
        (
            ResonatorPair,
            RenderPlan::set_resonator_control,
            &[
                (70, 330., true),
                (71, 4., true),
                (72, 660., true),
                (73, 5., true),
            ],
        ),
        (
            ResonatorBank,
            RenderPlan::set_resonator_control,
            &[
                (74, 330., true),
                (75, 440., true),
                (76, 550., true),
                (77, 660., true),
                (78, 0.3, true),
                (79, 0.8, true),
            ],
        ),
        (
            Formant,
            RenderPlan::set_resonator_control,
            &[(80, 3., false), (81, 0.2, true), (82, 0.7, true)],
        ),
        (
            Crossover,
            |p, id, _, v| p.set_crossover(id, v),
            &[(83, 800., true)],
        ),
        (
            Multiband,
            RenderPlan::set_multiband_control,
            &[
                (84, 250., true),
                (85, 2000., true),
                (86, 0.2, false),
                (87, 3., false),
                (88, 0.3, false),
                (89, 2., false),
                (90, 0.4, false),
                (91, 4., false),
                (92, 0.7, true),
                (93, 0.01, false),
                (94, 0.2, false),
            ],
        ),
        (
            TransientShaper,
            RenderPlan::set_transient_shaper,
            &[(95, 0.5, true), (96, -0.2, true), (97, 0.7, true)],
        ),
        (
            Waveshape,
            RenderPlan::set_shaper_control,
            &[
                (17, 1., false),
                (18, 2., false),
                (19, 0.5, false),
                (98, 2., false),
            ],
        ),
        (
            DiodeShaper,
            RenderPlan::set_shaper_control,
            &[(99, 0.8, false)],
        ),
        (
            Tape,
            RenderPlan::set_tape_control,
            &[
                (100, 3., true),
                (101, 0.1, true),
                (102, 0.4, true),
                (103, 0.5, true),
                (104, 0.8, true),
            ],
        ),
        (
            Amp,
            RenderPlan::set_amp_control,
            &[
                (105, 3., true),
                (106, 0.5, true),
                (107, 1.3, true),
                (108, 0.9, true),
                (109, 0.7, true),
                (110, 0.8, true),
            ],
        ),
        (
            Convolver,
            |p, id, _, v| p.set_convolution_mix(id, v),
            &[(111, 0.5, true)],
        ),
        (
            Cabinet,
            RenderPlan::set_cabinet_control,
            &[
                (112, 100., true),
                (113, 2000., true),
                (114, 220., true),
                (115, 0.4, true),
                (116, 0.8, true),
            ],
        ),
        (
            Rotary,
            RenderPlan::set_rotary_control,
            &[(117, 4., true), (118, 0.8, true), (119, 0.7, true)],
        ),
    ];
    for &(kind, set, controls) in cases {
        let mut rack = Rack::default();
        let source = rack.add(StereoInput).unwrap();
        let target = rack.add(kind).unwrap();
        let output = rack.add(StereoOutput).unwrap();
        for input in 0..kind.descriptor().inputs {
            rack.connect(edge(source, input % 2, target, input))
                .unwrap();
        }
        for port in 0..kind.descriptor().outputs {
            rack.connect(edge(target, port, output, port)).unwrap();
        }
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(plan.set_monitor(0.1));
        let unknown = NodeId::from_raw(9999).unwrap();
        let mut reference = plan.clone();
        for &(parameter, value, live) in controls {
            for id in [source, unknown] {
                assert!(
                    !set(&mut plan, id, parameter, value),
                    "{kind:?} {parameter}"
                );
                assert!(
                    !plan.smooth_control(id, parameter, value),
                    "{kind:?} {parameter}"
                );
            }
            assert!(
                !set(&mut plan, target, parameter, f64::NAN),
                "{kind:?} {parameter}"
            );
            assert!(
                !plan.smooth_control(target, parameter, f64::NAN),
                "{kind:?} {parameter}"
            );
            if !live {
                assert!(
                    !plan.smooth_control(target, parameter, value),
                    "{kind:?} {parameter}"
                );
            }
        }
        for i in 0..512 {
            let x = [(i as f32 * 0.13).sin() * 0.5, (i as f32 * 0.21).cos() * 0.4];
            assert_eq!(
                plan.sample_stereo_input(x),
                reference.sample_stereo_input(x),
                "{kind:?}"
            );
        }
        for &(parameter, value, live) in controls {
            assert!(
                set(&mut plan, target, parameter, value),
                "{kind:?} {parameter}"
            );
            if live {
                assert!(
                    plan.smooth_control(target, parameter, value),
                    "{kind:?} {parameter}"
                );
            }
        }
        assert!(plan.set_monitor(0.1));
        for i in 0..512 {
            let x = [(i as f32 * 0.13).sin() * 0.5, (i as f32 * 0.21).cos() * 0.4];
            assert!(
                plan.sample_stereo_input(x)
                    .iter()
                    .all(|v| v.is_finite() && v.abs() <= 0.1)
            );
        }
    }
}

#[test]
fn convolution_plan_budget_rejects_third_large_attachment_and_recovers_after_replacement() {
    use signalweft_dsp::sample::SampleBuffer;
    fn impulse(frames: usize) -> SampleBuffer {
        let size = (frames * 2) as u32;
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + size).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16_u32.to_le_bytes());
        wav.extend(1_u16.to_le_bytes());
        wav.extend(1_u16.to_le_bytes());
        wav.extend(48000_u32.to_le_bytes());
        wav.extend(96000_u32.to_le_bytes());
        wav.extend(2_u16.to_le_bytes());
        wav.extend(16_u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend(size.to_le_bytes());
        wav.resize(44 + size as usize, 0);
        wav[44..46].copy_from_slice(&16384_i16.to_le_bytes());
        SampleBuffer::from_wav(&wav).unwrap()
    }
    let mut rack = Rack::default();
    let src = rack.add(ModuleKind::StereoInput).unwrap();
    let a = rack.add(ModuleKind::Convolver).unwrap();
    let b = rack.add(ModuleKind::Convolver).unwrap();
    let c = rack.add(ModuleKind::Convolver).unwrap();
    let out = rack.add(ModuleKind::StereoOutput).unwrap();
    rack.connect(edge(src, 0, c, 0)).unwrap();
    rack.connect(edge(c, 0, out, 0)).unwrap();
    let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
    let large = impulse(16384);
    assert!(plan.set_sample_buffer(a, large.clone()));
    assert!(plan.set_sample_buffer(b, large.clone()));
    assert!(!plan.set_sample_buffer(c, large.clone()));
    assert!(!plan.set_sample_buffer(src, large.clone()));
    assert!(!plan.set_sample_buffer(NodeId::from_raw(9999).unwrap(), large.clone()));
    assert!(plan.set_monitor(0.1));
    for _ in 0..8192 {
        plan.sample_stereo_input([0.0; 2]);
    }
    let bypass = plan.sample_stereo_input([0.5, 0.0])[0];
    assert!((bypass - 0.05).abs() < 1e-7);
    assert!(plan.set_sample_buffer(a, impulse(1)));
    assert!(plan.set_sample_buffer(c, impulse(16383)));
    let wet = plan.sample_stereo_input([0.5, 0.0])[0];
    assert!((wet - 0.025).abs() < 1e-7);
}

#[test]
fn explicit_graph_capture_is_inactive_until_armed_and_budgeted() {
    let mut rack = Rack::default();
    let source = rack.add(ModuleKind::Constant).unwrap();
    let recorder = rack.add(ModuleKind::GraphRecorder).unwrap();
    rack.connect(edge(source, 0, recorder, 0)).unwrap();
    let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
    assert!(plan.set_constant(source, 0.25));
    plan.sample_stereo();
    assert_eq!(plan.recorded_frames(recorder), 0);
    assert!(!plan.arm_graph_recorder(source, 3));
    assert!(!plan.arm_graph_recorder(recorder, 40001));
    assert!(plan.arm_graph_recorder(recorder, 3));
    plan.sample_stereo();
    assert_eq!(plan.recorded_frame(recorder, 0), None);
    plan.sample_stereo();
    plan.sample_stereo();
    assert_eq!(plan.recorded_frames(recorder), 3);
    assert_eq!(plan.recorded_frame(recorder, 2), Some([0.25, 0.]));
    assert!(!plan.stop_graph_recorder(recorder));
    assert!(plan.clear_graph_recorder(recorder));
    assert_eq!(plan.recorded_frame(recorder, 0), None);
    let mut many = Rack::default();
    for _ in 0..17 {
        many.add(ModuleKind::GraphRecorder).unwrap();
    }
    assert!(RenderPlan::compile(&many, 384000).is_err());
}

#[test]
fn timestamped_midi_routes_before_render_and_preserves_equal_frame_order() {
    use signalweft_dsp::midi::MidiEvent;
    let mut rack = Rack::default();
    let poly = rack.add(ModuleKind::PolySynth).unwrap();
    let out = rack.add(ModuleKind::StereoOutput).unwrap();
    rack.connect(edge(poly, 0, out, 0)).unwrap();
    let mut plan = RenderPlan::compile(&rack, 8000).unwrap();
    let on = MidiEvent::parse(&[0x93, 69, 100]).unwrap();
    let off = MidiEvent::parse(&[0x83, 69, 0]).unwrap();
    assert!(plan.set_midi_route_control(poly, 341, 8.));
    assert!(plan.set_midi_route_control(poly, 342, 0.));
    assert!(plan.schedule_midi_event(poly, 8, on));
    assert!(plan.schedule_midi_event(poly, 8, MidiEvent::parse(&[0xa3, 69, 127]).unwrap()));
    assert!(plan.schedule_midi_event(poly, 16, off));
    assert!(!plan.schedule_midi_event(out, 8, on));
    for _ in 0..8 {
        plan.sample_stereo();
        assert_eq!(plan.active_voices(poly), Some(0));
    }
    plan.sample_stereo();
    assert_eq!(plan.active_voices(poly), Some(1));
    assert!(!plan.schedule_midi_event(poly, 7, on));
    for _ in 9..16 {
        plan.sample_stereo();
    }
    plan.sample_stereo();
    assert_eq!(plan.active_voices(poly), Some(0));
    assert!(plan.midi_event(poly, on));
    assert_eq!(plan.active_voices(poly), Some(1));
    assert!(plan.set_midi_route_control(poly, 341, 1.));
    assert_eq!(plan.active_voices(poly), Some(0));
    assert!(!plan.midi_event(poly, on));
}

#[test]
fn midi_layers_overlap_and_release_and_changes_clear_old_voices() {
    use signalweft_dsp::midi::MidiEvent;
    let mut rack = Rack::default();
    let a = rack.add(ModuleKind::PolySynth).unwrap();
    let b = rack.add(ModuleKind::PolySynth).unwrap();
    let out = rack.add(ModuleKind::StereoOutput).unwrap();
    rack.connect(edge(a, 0, out, 0)).unwrap();
    rack.connect(edge(b, 0, out, 1)).unwrap();
    let mut p = RenderPlan::compile(&rack, 48000).unwrap();
    assert!(p.set_midi_route_control(a, 347, 69.));
    assert!(p.set_midi_route_control(b, 346, 69.));
    for (note, count) in [(68, 1), (69, 2), (70, 1)] {
        let on = MidiEvent::parse(&[0x90, note, 100]).unwrap();
        let off = MidiEvent::parse(&[0x80, note, 0]).unwrap();
        assert_eq!(p.broadcast_midi_event(on), count);
        assert_eq!(p.broadcast_midi_event(off), count);
        assert_eq!(p.active_voices(a), Some(0));
        assert_eq!(p.active_voices(b), Some(0));
    }
    assert_eq!(
        p.broadcast_midi_event(MidiEvent::parse(&[0x90, 69, 100]).unwrap()),
        2
    );
    assert!(p.set_midi_route_control(a, 347, 68.));
    assert_eq!(p.active_voices(a), Some(0));
    assert_eq!(p.active_voices(b), Some(1));
}

#[test]
fn recovery_clears_one_target_and_preserves_independent_schedule_and_settings() {
    use signalweft_dsp::midi::MidiEvent;
    let mut rack = Rack::default();
    let a = rack.add(ModuleKind::PolySynth).unwrap();
    let b = rack.add(ModuleKind::PolySynth).unwrap();
    let out = rack.add(ModuleKind::StereoOutput).unwrap();
    let mut p = RenderPlan::compile(&rack, 8000).unwrap();
    let on = MidiEvent::parse(&[0x93, 69, 100]).unwrap();
    assert!(p.set_midi_route_control(a, 341, 8.));
    assert!(p.set_midi_route_control(a, 342, 0.));
    assert!(p.midi_event(a, on));
    assert!(p.midi_event(b, on));
    assert!(p.schedule_midi_event(a, 2, on));
    let off = MidiEvent::parse(&[0x83, 69, 0]).unwrap();
    assert!(p.schedule_midi_event(b, 2, off));
    assert!(!p.recover_midi_target(out));
    assert!(p.recover_midi_target(a));
    assert_eq!(p.active_voices(a), Some(0));
    assert_eq!(p.active_voices(b), Some(1));
    for _ in 0..3 {
        p.sample_stereo();
    }
    assert_eq!(p.active_voices(a), Some(0));
    assert_eq!(p.active_voices(b), Some(0));
    assert!(!p.midi_event(a, MidiEvent::parse(&[0x90, 69, 100]).unwrap()));
    assert!(p.midi_event(a, on));
    assert_eq!(p.active_voices(a), Some(1));
}

#[test]
fn processor_bypass_preserves_dry_mono_and_independent_stereo_and_rejects_feedback_delay() {
    use ModuleKind::*;
    for &kind in ModuleKind::ALL {
        let channels = kind.bypass_channels();
        let d = kind.descriptor();
        if channels > 0 {
            assert_eq!(d.outputs, channels);
            assert!(d.inputs >= channels);
        }
        let mut rack = Rack::default();
        let input = rack.add(StereoInput).unwrap();
        let processor = rack.add(kind).unwrap();
        let out = rack.add(StereoOutput).unwrap();
        for c in 0..channels {
            rack.connect(edge(input, c, processor, c)).unwrap();
            rack.connect(edge(processor, c, out, c)).unwrap();
        }
        let mut p = RenderPlan::compile(&rack, 48000).unwrap();
        assert!(!p.set_bypass(NodeId::from_raw(9999).unwrap(), true));
        assert_eq!(p.set_bypass(processor, true), channels > 0, "{kind:?}");
        if channels > 0 {
            assert!(p.set_monitor(0.1));
            for _ in 0..4096 {
                p.sample_stereo_input([0., 0.]);
            }
            let y = p.sample_stereo_input([0.5, -0.25]);
            assert!((y[0] - 0.05).abs() < 1e-6, "{kind:?}");
            assert!(
                (y[1] - if channels == 2 { -0.025 } else { 0. }).abs() < 1e-6,
                "{kind:?}"
            );
            assert!(p.set_bypass(processor, false));
        }
    }
    assert_eq!(UnitDelay.bypass_channels(), 0);
    assert_eq!(GraphRecorder.bypass_channels(), 0);
}

#[test]
fn processor_metrics_follow_exact_rendered_frames_and_host_blocks() {
    let mut rack = Rack::default();
    rack.add(ModuleKind::StereoOutput).unwrap();
    let mut p = RenderPlan::compile(&rack, 48000).unwrap();
    assert!(!p.observe_processor_block(1, None));
    p.render_stereo(&mut [[0.; 2]; 128]);
    p.render(&mut [0.; 64]);
    for _ in 0..32 {
        p.sample_stereo();
    }
    assert!(p.observe_processor_block(32, Some(1_000_000)));
    assert!(!p.observe_processor_block(1, None));
    assert_eq!(
        p.processor_reading().fields(),
        [224, 3, 32, 128, 1, 1_000_000, 1_000_000, 666_666, 1]
    );
    assert!(p.reset_io_state());
    assert_eq!(p.processor_reading().blocks, 0);
}

#[test]
fn graph_budget_reports_capped_storage_media_and_bypass_without_changing_limits() {
    use ModuleKind::*;
    let mut rack = Rack::default();
    let delay = rack.add(StereoDelay).unwrap();
    let player = rack.add(SamplePlayer).unwrap();
    let poly = rack.add(PolySample).unwrap();
    let scrub = rack.add(SampleScrub).unwrap();
    let cloud = rack.add(SampleCloud).unwrap();
    let ir = rack.add(Convolver).unwrap();
    let out = rack.add(StereoOutput).unwrap();
    rack.connect(edge(delay, 0, out, 0)).unwrap();
    let mut p = RenderPlan::compile(&rack, 48000).unwrap();
    let budget = p.graph_budget();
    assert_eq!(budget.nodes, 7);
    assert_eq!(budget.cables, 1);
    assert_eq!(budget.sample_rate, 48000);
    assert!(budget.bounded_state_bytes > 0);
    assert!(budget.bounded_state_bytes <= signalweft_dsp::plan::MAX_BOUNDED_STATE_BYTES);
    // Mathematical PCM, empty of musical content.
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend(40_u32.to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(2_u16.to_le_bytes());
    wav.extend(48000_u32.to_le_bytes());
    wav.extend(192000_u32.to_le_bytes());
    wav.extend(4_u16.to_le_bytes());
    wav.extend(16_u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(4_u32.to_le_bytes());
    wav.extend([0; 4]);
    let buffer = signalweft_dsp::sample::SampleBuffer::from_wav(&wav).unwrap();
    assert!(p.set_sample_buffer(player, buffer.clone()));
    assert!(p.set_sample_buffer(poly, buffer.clone()));
    assert!(p.set_sample_buffer(scrub, buffer.clone()));
    assert!(p.set_sample_buffer(cloud, buffer.clone()));
    assert!(p.set_sample_buffer(ir, buffer));
    assert!(p.set_bypass(delay, true));
    let b = p.graph_budget();
    assert_eq!(b.sample_frames, 4);
    assert_eq!(b.ir_taps, 1);
    assert_eq!(b.bypassed_nodes, 1);
    assert_eq!(
        b.fields(),
        [
            7,
            256,
            1,
            1024,
            budget.bounded_state_bytes,
            33554432,
            4,
            262144,
            1,
            32768,
            1
        ]
    );
}

#[test]
fn diffusion_preflight_charges_worst_case_state_before_allocation() {
    use ModuleKind::*;
    let mut rack = Rack::default();
    let _ = rack.add(StereoDiffusion).unwrap();
    let _ = rack.add(StereoOutput).unwrap();
    let one = RenderPlan::compile(&rack, 384000)
        .unwrap()
        .graph_budget()
        .bounded_state_bytes;
    assert!(one > 135000 && one < 160000);
    for _ in 0..254 {
        rack.add(StereoDiffusion).unwrap();
    }
    assert!(matches!(
        RenderPlan::compile(&rack, 384000),
        Err(signalweft_dsp::rack::RackError::ResourceLimit)
    ));
}

#[test]
fn fm_offset_and_reset_controls_only_apply_to_frequency_modulation() {
    use ModuleKind::*;
    let mut rack = Rack::default();
    let fm = rack.add(FrequencyModulation).unwrap();
    let sine = rack.add(Sine).unwrap();
    let out = rack.add(StereoOutput).unwrap();
    rack.connect(edge(fm, 0, out, 0)).unwrap();
    let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
    assert!(plan.set_fm_offset(fm, -1000.));
    assert!(plan.smooth_control(fm, 422, 1000.));
    assert!(plan.set_reset_phase(fm, 0.25));
    for id in [sine, out] {
        assert!(!plan.set_fm_offset(id, 1.));
        assert!(!plan.smooth_control(id, 422, 1.));
    }
    assert!(!plan.set_fm_offset(fm, f64::NAN));
    assert!(!plan.smooth_control(fm, 422, 20001.));
}

#[test]
fn imported_wavetable_bank_budget_is_atomic_and_shared() {
    use ModuleKind::*;
    let mut rack = Rack::default();
    let ids: Vec<_> = (0..5).map(|_| rack.add(Wavetable).unwrap()).collect();
    let sine = rack.add(Sine).unwrap();
    let _ = rack.add(StereoOutput).unwrap();
    let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
    let make = |frames: usize| {
        let bytes = (frames * 2) as u32;
        let mut data = b"RIFF".to_vec();
        data.extend((36 + bytes).to_le_bytes());
        data.extend(b"WAVEfmt ");
        data.extend(16_u32.to_le_bytes());
        data.extend(1_u16.to_le_bytes());
        data.extend(1_u16.to_le_bytes());
        data.extend(48000_u32.to_le_bytes());
        data.extend(96000_u32.to_le_bytes());
        data.extend(2_u16.to_le_bytes());
        data.extend(16_u16.to_le_bytes());
        data.extend(b"data");
        data.extend(bytes.to_le_bytes());
        data.resize(44 + bytes as usize, 0);
        signalweft_dsp::sample::SampleBuffer::from_wav(&data).unwrap()
    };
    for id in &ids[..4] {
        assert!(plan.set_sample_buffer(*id, make(2048)));
    }
    let before = plan.graph_budget();
    assert_eq!(before.sample_frames, 8192);
    assert_eq!(before.bounded_state_bytes, 16 * 7 * 512 * 4);
    assert!(!plan.set_sample_buffer(ids[4], make(512)));
    assert!(!plan.set_sample_buffer(ids[0], make(513)));
    assert!(!plan.set_sample_buffer(sine, make(512)));
    assert_eq!(plan.graph_budget(), before);
    assert!(plan.set_sample_buffer(ids[0], make(512)));
    assert!(plan.set_sample_buffer(ids[4], make(1536)));
    assert_eq!(plan.graph_budget(), before);
}

#[test]
fn stereo_precedence_delay_charges_exact_bounded_storage() {
    let mut rack = Rack::default();
    rack.add(ModuleKind::StereoPrecedence).unwrap();
    for rate in [8000, 48000, 96000, 384000] {
        let p = RenderPlan::compile(&rack, rate).unwrap();
        assert_eq!(
            p.graph_budget().bounded_state_bytes,
            2 * ((f64::from(rate) * 0.04).ceil() as usize + 2) * 4
        );
    }
}

#[test]
fn stereo_flanger_charges_both_short_delay_lines() {
    let mut rack = Rack::default();
    rack.add(ModuleKind::StereoFlanger).unwrap();
    for rate in [8000, 48000, 96000, 384000] {
        let p = RenderPlan::compile(&rack, rate).unwrap();
        assert_eq!(
            p.graph_budget().bounded_state_bytes,
            2 * ((f64::from(rate) * 0.01).ceil() as usize + 2) * 4
        );
    }
}

#[test]
fn selective_spectral_hold_charges_preallocated_heap_and_resource_limit() {
    let mut rack = Rack::default();
    rack.add(ModuleKind::StereoSpectralHold).unwrap();
    let single = RenderPlan::compile(&rack, 48000)
        .unwrap()
        .graph_budget()
        .bounded_state_bytes;
    assert!(single > 200_000);
    rack.add(ModuleKind::StereoSpectralHold).unwrap();
    assert_eq!(
        RenderPlan::compile(&rack, 96000)
            .unwrap()
            .graph_budget()
            .bounded_state_bytes,
        2 * single
    );
    for _ in 2..256 {
        rack.add(ModuleKind::StereoSpectralHold).unwrap();
    }
    assert!(matches!(
        RenderPlan::compile(&rack, 48000),
        Err(RackError::ResourceLimit)
    ));
}

#[test]
fn parallel_alignment_matches_fixed_spectral_latency_in_render_plan() {
    use ModuleKind::*;
    let mut r = Rack::default();
    let input = r.add(StereoInput).unwrap();
    let spectral = r.add(StereoSpectralBand).unwrap();
    let align = r.add(StereoLatencyAlign).unwrap();
    let out = r.add(StereoOutput).unwrap();
    r.connect(edge(input, 0, spectral, 0)).unwrap();
    r.connect(edge(input, 0, align, 0)).unwrap();
    r.connect(edge(spectral, 0, out, 0)).unwrap();
    r.connect(edge(align, 0, out, 1)).unwrap();
    assert_eq!(StereoSpectralBand.fixed_latency_frames(), 1024);
    assert_eq!(StereoLatencyAlign.fixed_latency_frames(), 0);
    let mut plan = RenderPlan::compile(&r, 48000).unwrap();
    assert!(plan.set_monitor(0.1));
    assert!(plan.set_latency_align_control(align, 641, 1024.));
    let mut y = [[0.; 2]; 1];
    for _ in 0..4096 {
        assert!(plan.render_stereo_input(&[[0.; 2]], &mut y));
    }
    for i in 0..2048 {
        assert!(plan.render_stereo_input(&[[if i == 0 { 0.5 } else { 0. }, 0.]], &mut y));
        assert!((y[0][0] - y[0][1]).abs() < 1e-7);
        if i == 1024 {
            assert!((y[0][0] - 0.05).abs() < 1e-7);
        }
    }
}

#[test]
fn spectral_history_budget_rejects_excess_before_large_allocations() {
    let mut r = Rack::default();
    for _ in 0..96 {
        r.add(ModuleKind::StereoSpectralDelay).unwrap();
    }
    assert!(matches!(
        RenderPlan::compile(&r, 48000),
        Err(signalweft_dsp::rack::RackError::ResourceLimit)
    ));
}

#[test]
fn coupled_string_buffers_are_charged_before_allocation() {
    let mut rack = Rack::default();
    rack.add(ModuleKind::CoupledStrings).unwrap();
    let p = RenderPlan::compile(&rack, 384000).unwrap();
    assert_eq!(p.graph_budget().bounded_state_bytes, 2 * (19200 + 2) * 4);
    for _ in 1..256 {
        rack.add(ModuleKind::CoupledStrings).unwrap();
    }
    assert!(matches!(
        RenderPlan::compile(&rack, 384000),
        Err(signalweft_dsp::rack::RackError::ResourceLimit)
    ));
}

#[test]
fn physical_model_render_is_invariant_under_block_partition() {
    use ModuleKind::*;
    for rate in [8000, 48000, 96000, 384000] {
        for kind in [
            PluckedString,
            DrivenWaveguide,
            ModalPercussion,
            CoupledStrings,
        ] {
            let mut r = Rack::default();
            let input = r.add(StereoInput).unwrap();
            let model = r.add(kind).unwrap();
            let out = r.add(StereoOutput).unwrap();
            r.connect(edge(input, 0, model, 0)).unwrap();
            r.connect(edge(input, 1, model, 1)).unwrap();
            r.connect(edge(input, 1, model, 2)).unwrap();
            if kind == ModalPercussion {
                r.connect(edge(input, 1, model, 3)).unwrap();
            }
            r.connect(edge(model, 0, out, 0)).unwrap();
            r.connect(edge(
                model,
                if kind == CoupledStrings { 1 } else { 0 },
                out,
                1,
            ))
            .unwrap();
            let mut a = RenderPlan::compile(&r, rate).unwrap();
            assert!(a.set_monitor(0.1));
            let mut b = a.clone();
            let input: Vec<[f32; 2]> = (0..4096)
                .map(|i| {
                    [
                        if i % 251 == 0 { 0.125 } else { 0. },
                        (i % 97) as f32 / 128.,
                    ]
                })
                .collect();
            let mut x = vec![[0.; 2]; input.len()];
            let mut y = x.clone();
            assert!(a.render_stereo_input(&input, &mut x));
            for (src, dst) in input.chunks(73).zip(y.chunks_mut(73)) {
                assert!(b.render_stereo_input(src, dst));
            }
            assert_eq!(x, y);
            assert!(x.iter().flatten().all(|v| v.is_finite() && v.abs() <= 0.1));
        }
    }
}

#[test]
fn declared_buffering_path_range_is_conservative_and_tracks_bypass_and_alignment() {
    use ModuleKind::*;
    use signalweft_dsp::plan::DeclaredPathLatency::{Disconnected, Known, Unknown};
    let mut r = Rack::default();
    let input = r.add(StereoInput).unwrap();
    let band = r.add(StereoSpectralBand).unwrap();
    let limit = r.add(Limiter).unwrap();
    let align = r.add(StereoLatencyAlign).unwrap();
    let out = r.add(StereoOutput).unwrap();
    let empty = r.add(Through).unwrap();
    r.connect(edge(input, 0, band, 0)).unwrap();
    r.connect(edge(band, 0, limit, 0)).unwrap();
    r.connect(edge(input, 1, align, 1)).unwrap();
    r.connect(edge(limit, 0, out, 0)).unwrap();
    r.connect(edge(align, 1, out, 1)).unwrap();
    let mut p = RenderPlan::compile(&r, 48000).unwrap();
    assert_eq!(
        p.declared_path_latency(out),
        Some(Known {
            earliest: 1024,
            latest: 1264
        })
    );
    assert_eq!(p.declared_path_latency(empty), Some(Disconnected));
    assert!(p.set_latency_align_control(align, 641, 1264.));
    assert_eq!(
        p.declared_path_latency(out),
        Some(Known {
            earliest: 1264,
            latest: 1264
        })
    );
    assert!(p.set_bypass(limit, true));
    assert_eq!(
        p.declared_path_latency(out),
        Some(Known {
            earliest: 1024,
            latest: 1264
        })
    );
    let delay = r.add(Delay).unwrap();
    r.connect(edge(input, 0, delay, 0)).unwrap();
    r.connect(edge(delay, 0, out, 0)).unwrap();
    let mut p = RenderPlan::compile(&r, 48000).unwrap();
    assert_eq!(p.declared_path_latency(out), Some(Unknown));
    assert!(p.set_cable_gain(edge(delay, 0, out, 0), 0.));
    assert_eq!(
        p.declared_path_latency(out),
        Some(Known {
            earliest: 1024,
            latest: 1264
        })
    );
}
#[test]
fn declared_buffering_does_not_pretend_feedback_or_variable_spectral_delay_is_known() {
    use ModuleKind::*;
    use signalweft_dsp::plan::DeclaredPathLatency::Unknown;
    let mut r = Rack::default();
    let source = r.add(Sine).unwrap();
    let feedback = r.add(UnitDelay).unwrap();
    let gain = r.add(Gain).unwrap();
    let out = r.add(StereoOutput).unwrap();
    r.connect(edge(source, 0, gain, 0)).unwrap();
    r.connect(edge(feedback, 0, gain, 0)).unwrap();
    r.connect(edge(gain, 0, feedback, 0)).unwrap();
    r.connect(edge(gain, 0, out, 0)).unwrap();
    let p = RenderPlan::compile(&r, 48000).unwrap();
    assert_eq!(p.declared_path_latency(out), Some(Unknown));
    let mut r = Rack::default();
    let s = r.add(Sine).unwrap();
    let d = r.add(StereoSpectralDelay).unwrap();
    let o = r.add(StereoOutput).unwrap();
    r.connect(edge(s, 0, d, 0)).unwrap();
    r.connect(edge(d, 0, o, 0)).unwrap();
    assert_eq!(
        RenderPlan::compile(&r, 48000)
            .unwrap()
            .declared_path_latency(o),
        Some(Unknown)
    );
}

#[test]
fn batched_declared_path_snapshot_matches_individual_queries_and_stays_sorted() {
    use ModuleKind::*;
    let empty = RenderPlan::compile(&Rack::default(), 48000).unwrap();
    assert!(empty.declared_latency_snapshot().is_empty());
    let mut r = Rack::default();
    let out = r.add(StereoOutput).unwrap();
    let source = r.add(Sine).unwrap();
    let limiter = r.add(Limiter).unwrap();
    let unknown = r.add(Delay).unwrap();
    let disconnected = r.add(Through).unwrap();
    r.connect(edge(source, 0, limiter, 0)).unwrap();
    r.connect(edge(limiter, 0, out, 0)).unwrap();
    r.connect(edge(source, 0, unknown, 0)).unwrap();
    r.connect(edge(unknown, 0, out, 1)).unwrap();
    let mut p = RenderPlan::compile(&r, 48000).unwrap();
    for _ in 0..2 {
        let snapshot = p.declared_latency_snapshot();
        assert_eq!(snapshot.len(), 5);
        assert!(snapshot.windows(2).all(|w| w[0].0 < w[1].0));
        for (id, path) in snapshot {
            assert_eq!(p.declared_path_latency(id), Some(path));
        }
        assert!(p.set_bypass(limiter, true));
        assert!(p.set_cable_gain(edge(unknown, 0, out, 1), 0.));
    }
    assert_eq!(
        p.declared_path_latency(disconnected),
        Some(signalweft_dsp::plan::DeclaredPathLatency::Disconnected)
    );
}

#[test]
fn declared_path_packed_encoding_is_exact_and_keeps_sentinels_distinct() {
    use signalweft_dsp::plan::DeclaredPathLatency::{Disconnected, Known, Unknown};
    assert_eq!(
        Known {
            earliest: 123,
            latest: 456
        }
        .packed(),
        (123i64 << 32) | 456
    );
    assert_eq!(
        Known {
            earliest: 0,
            latest: 0
        }
        .packed(),
        0
    );
    assert_eq!(Unknown.packed(), -1);
    assert_eq!(Disconnected.packed(), -2);
}

#[test]
fn shared_authored_control_dispatch_keeps_scalar_target_and_bounds_exact() {
    let mut r = Rack::default();
    let dc = r.add(ModuleKind::Constant).unwrap();
    let out = r.add(ModuleKind::StereoOutput).unwrap();
    r.connect(edge(dc, 0, out, 0)).unwrap();
    let mut a = RenderPlan::compile(&r, 48000).unwrap();
    let mut b = a.clone();
    assert!(a.set_authored_control(dc, 4, 0.5));
    assert!(b.set_constant(dc, 0.5));
    assert!(a.set_monitor(0.1));
    assert!(b.set_monitor(0.1));
    for _ in 0..128 {
        assert_eq!(a.sample_stereo(), b.sample_stereo());
    }
    assert!(!a.set_authored_control(dc, 4, f64::NAN));
    assert!(!a.set_authored_control(dc, 0, 440.));
    assert!(!a.set_authored_control(dc, 3, 0.5));
    assert!(!a.set_authored_control(dc, u32::MAX, 0.));
    // Every public stable identifier must reject an absent target before modifying state.
    let absent = NodeId::from_raw(1_000_000).unwrap();
    for parameter in 0..=737 {
        assert!(!a.set_authored_control(absent, parameter, 0.));
        assert!(!a.set_authored_control(absent, parameter, 1.));
    }
}

#[test]
fn authored_smoothing_events_are_bounded_atomic_and_block_partition_invariant() {
    use signalweft_dsp::plan::{MAX_AUTHORED_AUTOMATION_EVENTS, TimedControl};
    let mut rack = Rack::default();
    let dc = rack.add(ModuleKind::Constant).unwrap();
    let out = rack.add(ModuleKind::StereoOutput).unwrap();
    rack.connect(edge(dc, 0, out, 0)).unwrap();
    let mut a = RenderPlan::compile(&rack, 8000).unwrap();
    let mut manual = a.clone();
    assert!(a.set_monitor(0.1));
    assert!(manual.set_monitor(0.1));
    let event = TimedControl {
        frame: 8,
        id: dc,
        parameter: 4,
        value: 0.5,
    };
    assert!(!a.prepare_authored_automation(vec![event; MAX_AUTHORED_AUTOMATION_EVENTS + 1]));
    assert!(!a.prepare_authored_automation(vec![event, TimedControl { frame: 7, ..event }]));
    assert!(!a.prepare_authored_automation(vec![TimedControl { id: out, ..event }]));
    let before = a.graph_budget().bounded_state_bytes;
    assert!(a.prepare_authored_automation(vec![event]));
    assert_eq!(
        a.graph_budget().bounded_state_bytes - before,
        std::mem::size_of::<TimedControl>()
    );
    let mut rendered = [[0.; 2]; 64];
    a.render_stereo(&mut rendered[..13]);
    a.render_stereo(&mut rendered[13..]);
    for (i, frame) in rendered.into_iter().enumerate() {
        if i == 8 {
            assert!(manual.smooth_control(dc, 4, 0.5));
        }
        assert_eq!(frame, manual.sample_stereo());
    }
    assert!(!a.prepare_authored_automation(vec![]));
    // Two equal-frame events preserve authored order; the final event wins.
    let mut same = RenderPlan::compile(&rack, 8000).unwrap();
    let mut expected = same.clone();
    assert!(same.set_monitor(0.1));
    assert!(expected.set_monitor(0.1));
    assert!(same.prepare_authored_automation(vec![
        event,
        TimedControl {
            value: -0.25,
            ..event
        }
    ]));
    for i in 0..64 {
        if i == 8 {
            assert!(expected.smooth_control(dc, 4, 0.5));
            assert!(expected.smooth_control(dc, 4, -0.25));
        }
        assert_eq!(same.sample_stereo(), expected.sample_stereo());
    }
}

#[test]
fn graph_preparation_fits_one_mib_thread_stack() {
    std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(|| {
            for &kind in ModuleKind::ALL {
                let mut rack = Rack::default();
                rack.add(kind).unwrap();
                assert!(RenderPlan::compile(&rack, 48000).is_ok(), "{kind:?}");
            }
        })
        .unwrap()
        .join()
        .unwrap();
}
