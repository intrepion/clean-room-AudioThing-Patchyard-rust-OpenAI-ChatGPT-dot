#!/usr/bin/env python3
"""Focused semantic mutants in an isolated temporary copy, never the checkout."""
from pathlib import Path
import shutil
import subprocess
import tempfile
import os

root=Path(__file__).resolve().parent.parent/"crates/dsp"
mutants=[
 ('transport.rs', 'let boundary = 2 * bottom * u128::from(self.swing);', 'let boundary = 2 * bottom * 500;', 'swing exact odd boundary'),
 ('transport.rs', '(top % bottom) * 1000 + bottom * u128::from(self.phase_offset)', '(top % bottom) * 1000', 'explicit subdivision phase offset'),
 ('transport.rs', 'beat && frame.position.beat.is_multiple_of(u64::from(self.beats))', 'beat && !frame.position.beat.is_multiple_of(u64::from(self.beats))', 'transport exact downbeat'),
 ('sequencer.rs', 'self.mask & (1u64 << self.next) != 0', 'self.mask & (1u64 << self.next) == 0', 'Euclidean mask gate polarity'),
 ('pattern.rs', '1 => length - 1 - ordinal,', '1 => ordinal,', 'reverse traversal order'),
 ('pattern.rs', 'order[ordinal]', 'ordinal', 'seeded shuffle cycle order'),
 ('pattern.rs', 'let accepted = !rest\n', 'let accepted = rest\n', 'authored rest gate suppression'),
 ('pattern.rs', '(step.delay * rate).round() as u32', '(step.delay * rate).round() as u32 + 1', 'positive gate onset exact frame'),
 ('plan.rs', 'plan.rate = rate;', 'plan.rate = rate.round();', 'fixed host fractional gain rate'),
 ('transport.rs', '(rate * 60.0 * MICRO as f64).round() as u64', '(rate.round() * 60.0 * MICRO as f64).round() as u64', 'fixed host fractional phase denominator'),
 ('plan.rs', 'earliest: a.min(c),', 'earliest: a.max(c),', 'declared earliest path bound'),
 ('dynamics.rs', '(f64::from(rate) * LOOKAHEAD_SECONDS).round() as u64', '(f64::from(rate) * LOOKAHEAD_SECONDS).floor() as u64', 'lookahead fractional frame rounding'),
 ('delay.rs', '(self.decay * self.right_decay_ratio).clamp(0.05, 10.)', 'self.decay', 'independent right string decay'),
 ('delay.rs', '-self.coupling', 'self.coupling', 'coupled string cross polarity'),
 ('delay.rs', 'damped[c] * (1. - self.coupling)', 'damped[c]', 'coupled string self path gain'),
 ('delay.rs', '(target - self.pressure_memory) * self.pressure_coefficient', '(target + self.pressure_memory) * self.pressure_coefficient', 'waveguide pressure smoothing direction'),
 ('modal.rs', 'velocity.clamp(0., 1.)', '1.', 'modal strike velocity scale'),
 ('delay.rs', 'raw * (1. - self.noise_smoothing) + self.noise_memory * self.noise_smoothing', 'raw * (1. - self.noise_smoothing) - self.noise_memory * self.noise_smoothing', 'seeded pluck smoothing feedback sign'),
 ('delay.rs', 'delayed - self.pickup_amount * self.line.read(self.distance * self.pickup_position)', 'delayed + self.pickup_amount * self.line.read(self.distance * self.pickup_position)', 'differential string pickup polarity'),
 ('spectral.rs', 'let read = (self.cursor + MAX_ALIGNMENT_FRAMES - self.delay) % MAX_ALIGNMENT_FRAMES;', 'let read = (self.cursor + MAX_ALIGNMENT_FRAMES - self.delay + 1) % MAX_ALIGNMENT_FRAMES;', 'manual alignment exact frame offset'),
 ('spectral.rs', 'let d = (mag - *previous).max(0.);', 'let d = (mag - *previous).min(0.);', 'spectral flux positive-only novelty'),
 ('spectral.rs', '*bin = delayed;', '*bin = input;', 'spectral delay exact history lookup'),
 ('spectral.rs', 'let target = k as i32 + shift;', 'let target = k as i32 - shift;', 'signed spectral bin remapping'),
 ('spectral.rs', 'if mask[i] && weight > 0. {', 'if mask[i] && weight < 0. {', 'selected spectral bin hold'),
 ('spectral.rs', 'sum[ch] += self.carrier[ch][i].sample(input[ch], 0.) * self.env[i];', 'sum[ch] += self.carrier[ch][i].sample(input[ch], 0.);', 'vocoder silent modulator envelope'),
 ('spectral.rs', 'let magnitude = ma * (1. - blend) + mb * blend;', 'let magnitude = ma;', 'spectral cross-source magnitude interpolation'),
 ('spectral.rs', 'let target = if magnitude >= threshold { 1. } else { floor };', 'let target = if magnitude >= threshold { 1. } else { 1. };', 'spectral gate exact quiet-channel floor'),
 ('spectral.rs', '*w = if self.reject { 1. - pass } else { pass };', '*w = pass;', 'spectral band reject complement'),
 ('spectral.rs', 'self.output[i] = self.bins[i].re * self.window[i] + self.overlap[i];', 'self.output[i] = self.bins[i].re * self.window[i];', 'spectral overlap-add identity reconstruction'),
 ('sample.rs', 'result.last().is_none_or(|last| frame - *last >= min_gap)', 'result.last().is_none_or(|last| frame - *last >= 1)', 'sample onset minimum separation'),
 ('sample.rs', 'if rms - previous >= threshold {', 'if rms - previous >= threshold * 0.5 {', 'sample onset RMS rise threshold'),
 ('sample.rs', 'for sample in audio.chunks_exact(usize::from(bits / 8)) {\n        out.extend(sample.iter().rev().copied());', 'for sample in audio.chunks_exact(usize::from(bits / 8)) {\n        out.extend(sample.iter().copied());', 'AIFF edited copy endian conversion'),
 ('sample.rs', 'out.extend((frames.len() as u32).to_le_bytes());', 'out.extend((frames.len() as u32 + 1).to_le_bytes());', 'edited float WAV fact frame count'),
 ('sample.rs', 'f64::from(x * fade) * gain * 8388608.', 'f64::from(x * fade) * gain * 32768.', 'edited PCM24 exact quantization scale'),
 ('sample.rs', 'let window = 1. - (2. * f64::from(g.age) / f64::from(g.length - 1) - 1.).abs();', 'let window = 1. - (2. * f64::from(g.age) / f64::from(g.length) - 1.).abs();', 'sample cloud exact triangular endpoint'),
 ('sample.rs', '(self.center_pan + self.spread * slot).clamp(-1., 1.)', '(self.center_pan - self.spread * slot).clamp(-1., 1.)', 'polyphonic sample symmetric slot spread'),
 ('sample.rs', 'velocity.clamp(0., 1.).powf(self.velocity_curve)', 'velocity.clamp(0., 1.)', 'sample velocity response exponent'),
 ('sample.rs', 'envelope = envelope.min(frames_after as f64 / self.release_frames as f64);', 'envelope = envelope.min(1.);', 'polyphonic sample natural-end fade'),
 ('sample.rs', 'if connected && (!gate.is_finite() || gate < 0.5) {', 'if connected && (!gate.is_finite() || gate < 0.0) {', 'sample scrub gate threshold'),
 ('sample.rs', 'self.release_left -= 1;', 'self.release_left = self.release_left.saturating_sub(2);', 'sample falling gate frame countdown'),
 ('sample.rs', 'let reflected = self.position.min(period - self.position);', 'let reflected = self.position.min(span);', 'sample ping-pong reflection'),
 ('sample.rs', 'self.advance = self.buffer.as_ref().map_or(0, |b| {\n            (f64::from(b.rate) * PITCH_UNITS as f64 * (self.pitch / 12.).exp2())', 'self.advance = self.buffer.as_ref().map_or(0, |b| {\n            (f64::from(b.rate) * PITCH_UNITS as f64 * (self.pitch / 24.).exp2())', 'sample semitone octave ratio'),
 ('sample.rs', 'let m = slope(a - p, b - a);', 'let m = b - a;', 'shape-preserving cubic slope'),
 ('sample.rs', 'let weight = right.min((j + 1) * dst) - left.max(j * dst);', 'let weight = dst;', 'sample area-weighted reduction'),
 ('sample.rs', 'tail[0] * (1. - t) + head[0] * t', 'tail[0] * t + head[0] * (1. - t)', 'sample seam overlap endpoints'),
 ('sample.rs', '[x[0] - mean[0], x[1] - mean[1]]', '[x[0] + mean[0], x[1] - mean[1]]', 'sample DC subtraction'),
 ('sample.rs', '4 => [(l + r) * 0.5; 2],', '4 => [(l - r) * 0.5; 2],', 'sample average-to-mono channel mode'),
 ('sample.rs', 'end - 1 - index', 'start + index', 'sample selected range reverse order'),
 ('sample.rs', 'i as f32 / (fade_in - 1) as f32', 'i as f32 / fade_in as f32', 'sample fade exact boundary'),
 ('sample.rs', 'be_u32(chunk, 4) != Some(0)', 'be_u32(chunk, 4).is_none()', 'AIFF unsupported sound block mode'),
 ('sample.rs', '\n    for sample in audio.chunks_exact(sample_bytes) {\n        out.extend(sample.iter().rev().copied());', '\n    for sample in audio.chunks_exact(sample_bytes) {\n        out.extend(sample.iter().copied());', 'AIFF signed endian conversion'),
 ('sample.rs', 'u16_at(chunk, 18) != Some(bits)', 'u16_at(chunk, 18).is_none()', 'extensible WAV valid bits equality'),
 ('sample.rs', '(-1. ..=1.).contains(&value)', '(-2. ..=2.).contains(&value)', 'normalized float32 WAV bounds'),
 ('sample.rs', 'Self::Pcm8 => (f32::from(bytes[0]) - 128.) / 128.,', 'Self::Pcm8 => (f32::from(bytes[0]) - 127.) / 128.,', 'unsigned PCM8 midpoint'),
 ('sample.rs', 'i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f32 / 2147483648.', 'i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f32 / 1073741824.', 'PCM32 exact signed scaling'),
 ('sample.rs', 'let signed = i32::from_le_bytes([0, bytes[0], bytes[1], bytes[2]]) >> 8;', 'let signed = i32::from_le_bytes([0, bytes[0], bytes[1], bytes[2]]) >> 7;', 'PCM24 sign extension and exact scaling'),
 ('dynamics.rs', 'self.target / self.power.sqrt()', 'self.target * self.power.sqrt()', 'linked automatic gain RMS target'),
 ('filter.rs', 'let width = side + (low * (low_gain - 1.) + high * (high_gain - 1.)) * mix;', 'let width = side + (low * (high_gain - 1.) + high * (low_gain - 1.)) * mix;', 'frequency-selective width split gains'),
 ("utility.rs","let mid = if self.mode == 3 { a } else { filtered[0] };","let mid = if self.mode == 2 { a } else { filtered[0] };","mid-side DC removal preserves selected component"),
 ("nonlinear.rs","let zero = shape(mode, drive, 1., bias);","let zero = 0.;","stereo waveshaper zero-input bias correction"),
 ("filter.rs","let wet = first + high * self.deltas[1];","let wet = first - high * self.deltas[1];","dual shelf high gain polarity"),
 ("filter.rs","self.delta = 10_f64.powf(gain / 20.) - 1.;","self.delta = 10_f64.powf(-gain / 20.) - 1.;","parametric peak signed gain"),
 ("filter.rs","let wet = band * (1. - response) + (x - band) * response;","let wet = band * (1. - response) + (x + band) * response;","band notch complementary response"),
 ("modulation.rs","self.lines[i].write(dry + feedback * wet);","self.lines[i].write(dry - feedback * wet);","stereo flanger feedback polarity"),
 ("delay.rs","let delays = [(-signed).max(0.), signed.max(0.)];","let delays = [signed.max(0.), (-signed).max(0.)];","precedence delay channel sign"),
 ("noise.rs","self.target = if next > 1. {\n                    2. - next","self.target = if next > 1. {\n                    1.","random walk reflecting upper boundary"),
 ("control.rs","self.elapsed < self.times[1]","self.elapsed <= self.times[1]","AHR minimum hold sample count"),
 ("control.rs","self.blend.selected + if self.reverse { 2 } else { 1 }","self.blend.selected + if self.reverse { 1 } else { 2 }","sequential switch direction and wrap"),
 ("control.rs","x >= (index + 1) as f64 / 3. + self.hysteresis","x >= (index + 1) as f64 / 3. - self.hysteresis","CV selector entry hysteresis"),
 ("control.rs","self.width < self.age","self.width > self.age","pulse measurement complete-cycle validity"),
 ("control.rs","self.deadlines[self.head] <= self.frame","self.deadlines[self.head] < self.frame","queued trigger exact deadline"),
 ("control.rs","self.remaining = self.count - 1;","self.remaining = self.count;","trigger burst exact pulse count"),
 ("detector.rs","0 => (l.abs().max(r.abs()), (l * l + r * r) * 0.5),","0 => (l.abs().max(r.abs()), l * l + r * r),","linked stereo RMS mean energy"),
 ("control.rs","2 => a ^ b,","2 => a || b,","bipolar XOR truth table"),
 ("control.rs","let subdivision = self.age * self.factor / self.period;","let subdivision = self.age / self.period;","clock multiplier subdivision timing"),
 ("noise.rs","self.held = self.degrees[(rank % self.count) as usize] + 12 * (rank / self.count);","self.held = self.degrees[(rank % self.count) as usize];","random scale octave selection"),
 ("control.rs","let b_trigger = if self.shared { ta } else { tb };","let b_trigger = if self.shared { tb } else { ta };","dual hold independent versus shared trigger"),
 ("utility.rs","let ga = a + (a.sqrt() - a) * law;","let ga = a;","crossfader equal-power A gain"),
 ("control.rs","let direction = usize::from(change < 0.);","let direction = usize::from(change > 0.);","asymmetric slew direction"),
 ("utility.rs","self.width + if self.inside { self.margin } else { 0. }","self.width + if self.inside { 0. } else { self.margin }","window comparator exit hysteresis"),
 ("dynamics.rs","self.power += (instant - self.power) * self.rms_coefficient;","self.power = instant * (self.rms_coefficient*0.0+1.0);","linked RMS detector time constant"),
 ("dynamics.rs","self.sustain.tick() * (-delta).max(0.)","self.sustain.tick() * delta.max(0.)","linked stereo transient independent tail"),
 ("lib.rs","!(0.0..=0.2).contains(&gain)","!(0.0..=0.3).contains(&gain)","monitor ceiling"),
 ("ramp.rs","self.current = self.target;","self.current += self.delta * 0.5;","ramp exact endpoint"),
 ("sample.rs","\n        if frames > MAX_SAMPLE_FRAMES {","\n        if frames > MAX_SAMPLE_FRAMES + 1 {","sample frame limit"),
 ("sample.rs","if (connected && high && !self.held) || (!connected && !self.started) {\n            match (self.settings.retrigger, self.active) {","if (connected && high && self.held) || (!connected && !self.started) {\n            match (self.settings.retrigger, self.active) {","sample rising edge"),
 ("sample.rs","self.advance = self.buffer.as_ref().map_or(0, |b| {\n            (f64::from(b.rate) * PITCH_UNITS as f64 * (self.pitch / 12.).exp2())","self.advance = self.buffer.as_ref().map_or(0, |b| {\n            (48000. * PITCH_UNITS as f64 * (self.pitch / 12.).exp2())","source-rate interpolation"),
 ("plan.rs","let side = (inputs[0] - inputs[1]) * 0.5 * width.tick();","let side = (inputs[0] - inputs[1]) * 0.5 * (width.tick()*0.0+1.0);","width control"),
 ("rack.rs","self.cables = original;","drop(original);","transaction rollback"),
 ("rack.rs","if draft.insert(cable, gain).is_some() {","if draft.insert(cable, gain).is_none() {","duplicate cable check"),
 ("transport.rs","if beat < 0 {","if beat <= 0 {","host preroll boundary"),
 ("utility.rs","if b.abs() < 1e-12 {","if b.abs() < 0.0 {","safe divide by zero"),
 ("granular.rs","wet * (2.0 / self.density as f64) * mix","wet * mix","granular density normalization"),
 ("reverb.rs","let injection = if self.frozen {","let injection = if !self.frozen {","reverb wet input isolation"),
 ("spring.rs","let y = delayed - g * x;","let y = delayed + g * x;","spring allpass energy"),
 ("filter.rs","((low * low + high * high) * 0.5).sqrt()","1.","tilt equalizer pivot normalization"),
 ("filter.rs","let low = l + (low2 - l) * slope;","let low = l;","variable low-pass slope blend"),
 ("modulation.rs","[self.phase, self.phase + phase_offset]","[self.phase, self.phase + phase_offset * 0.]","stereo phaser channel phase offset"),
 ("delay.rs","dry + delayed * self.feedforward.tick() * self.mix.tick()","dry - delayed * self.feedforward.tick() * self.mix.tick()","tuned comb feedforward polarity"),
 ("modulation.rs","bpm / 60. * [0.25, 0.5, 1., 2., 4.]","bpm / 120. * [0.25, 0.5, 1., 2., 4.]","tempo-linked stereo modulation rate"),
 ("modulation.rs","[self.phase, self.phase + spread]","[self.phase, self.phase + spread * 0.]","stereo chorus phase spread"),
 ("delay.rs","dry[i] * (1. - f) + rotated[i] * feedback","dry[i] + rotated[i] * feedback","frozen cross-delay injection isolation"),
 ("delay.rs","let gain = 10_f64.powf(-self.duck_db / 20.);","let gain = 1.;","delay wet ducking"),
 ("oscillator.rs","(Self::wave(lo + 1, self.phase, step, width) - a) * t","(Self::wave(lo + 1, self.phase, step, width) - a) * 0.","analytic adjacent-shape morph"),
 ("wavetable.rs","(sample(&banks[i + 1], phase, step) - a) * position.fract()","(sample(&banks[i + 1], phase, step) - a) * 0.","imported wavetable frame interpolation"),
 ("oscillator.rs","step + offset / rate","step - offset / rate","through-zero signed carrier offset"),
 ("oscillator.rs","[s * self.amplitude, c * self.amplitude]","[s * self.amplitude, s * self.amplitude]","quadrature phase separation"),
 ("detector.rs","self.age >= self.timeout","self.age > self.timeout","subharmonic silence deadline"),
 ("nonlinear.rs","self.feedback * self.error + noise","0. * self.error + noise","crusher quantization error feedback"),
 ("nonlinear.rs","(self.dry_power / self.wet_power).sqrt()","(self.wet_power / self.dry_power).sqrt()","exciter wet level matching"),
 ("modal.rs","let radius = 10_f64.powf(-3. / (rate * self.decay));","let radius = 10_f64.powf(-1. / (rate * self.decay));","modal independent T60"),
 ("delay.rs","let reflected = if self.reed { -damped } else { damped };","let reflected = damped;","waveguide negative reflection"),
 ("delay.rs","self.feedback = 10_f64.powf(-3. / (hz * self.decay));","self.feedback = 10_f64.powf(-1. / (hz * self.decay));","string roundtrip T60 decay"),
 ("delay.rs","let out = delayed - self.coefficient * y;","let out = delayed + self.coefficient * y;","diffusion allpass energy"),
 ("dynamics.rs","self.maximum_db * self.activation / 20.","self.maximum_db.abs() * self.activation / 20.","dynamic EQ signed change"),
 ("dynamics.rs","input[i] - band[i] * removal","input[i] + band[i] * removal","de-esser band subtraction"),
 ("dynamics.rs","((self.ratio - 1.) * below).clamp(-self.range_db, 0.)","((self.ratio - 1.) * below).clamp(-80., 0.)","expander attenuation cap"),
 ("dynamics.rs","let peak = if self.external {","let peak = if !self.external {","explicit stereo sidechain"),
 ("dynamics.rs","peak = peak.max((b + t * (slope + t * (quad + t * cube))).abs());","peak = peak.min((b + t * (slope + t * (quad + t * cube))).abs());","intersample peak estimate"),
 ("dynamics.rs",'if level >= self.threshold * (1. - self.hysteresis) {\n                self.remaining = self.hold;\n            } else if self.remaining > 0 {\n                self.remaining -= 1;','if level >= self.threshold * (1. - self.hysteresis) {\n                self.remaining = self.hold;\n            } else if self.remaining > 0 {\n                self.remaining = 0;',"gate hold duration"),
 ("dynamics.rs",'if power >= self.close_power {\n                self.remaining = self.hold;\n            } else if self.remaining > 0 {\n                self.remaining -= 1;','if power >= self.close_power {\n                self.remaining = self.hold;\n            } else if self.remaining > 0 {\n                self.remaining = 0;',"linked RMS gate hold duration"),
 ("sample.rs","if self.active || !(1..=self.frames.len()).contains(&frames) {","if self.active || (1..=self.frames.len()).contains(&frames) {","capture duration guard"),
 ("sample.rs","self.end - 1 - i","self.start + i","reverse sample traversal"),
 ("sample.rs","(32767.0 / 32768.0) / peak","(32767.0 / 32768.0) * peak","sample peak normalization"),
 ("sample.rs",".max_by_key(|(_, v)| self.epoch.wrapping_sub(v.born))",".min_by_key(|(_, v)| self.epoch.wrapping_sub(v.born))","oldest sampler voice stealing"),
 ("sample.rs","if index + 1 < voice.end {","if index + 1 < buffer.frames.len() {","slice boundary isolation"),
 ("pattern.rs","self.pitch = self.pitch_target;","self.pitch += self.pitch_delta * 0.5;","pattern glide endpoint"),
 ("pattern.rs","if elapsed - start < (end - start).div_ceil(2) {","if elapsed - start < end - start {","ratchet low interval"),
 ("pattern.rs","self.bank = 1 - self.bank;","self.bank = 0;","pattern bank chain"),
 ("cellular.rs","neighbors == 3 || (neighbors == 2 && cell(board, x, y, wrap))","neighbors == 4 || (neighbors == 2 && cell(board, x, y, wrap))","cellular birth rule"),
 ("transport.rs","self.events[0].0 == self.position.rendered_frames","self.events[0].0 < self.position.rendered_frames","absolute tempo timing"),
 ("plan.rs","if event.frame != frame {","if event.frame >= frame {","timestamped MIDI event timing"),
 ("midi.rs","self.mask & (1u16 << source) == 0","self.mask & (1u16 << source) != 0","MIDI channel filter"),
 ("tuning.rs","a + (b - a) * note.fract()","a","fractional scale interpolation"),
 ("midi.rs","&& !(self.range_a.min(self.range_b)..=self.range_a.max(self.range_b))","&& (self.range_a.min(self.range_b)..=self.range_a.max(self.range_b))","inclusive MIDI range filter"),
 ("midi_output.rs","if self.len + needed > CAPACITY {","if self.len + needed >= CAPACITY {","atomic MIDI output queue capacity"),
 ("plan.rs","is_some_and(|e| e.id != id)","is_some_and(|e| e.id == id)","targeted recovery schedule isolation"),
 ("plan.rs","if step.bypass_channels == 2 {","if step.bypass_channels == 1 {","independent stereo dry bypass"),
 ("waveform.rs","(max_period - min_period) <= period * 0.1","(max_period - min_period) >= period * 0.1","waveform cycle stability"),
 ("calibration.rs","self.hz.min(rate * 0.45)","self.hz","calibration Nyquist clamp"),
 ("waveform.rs","covariance += l * r;","covariance += l * l;","stereo correlation polarity"),
 ("plan.rs","*destination = self.sample_stereo_input(*frame);","*destination = self.sample_stereo();","external input block traversal"),
 ("spectrum.rs","* multiplier / self.coherent_sum","* multiplier / FFT_SIZE as f64","coherent spectral gain"),
]
with tempfile.TemporaryDirectory(prefix="signalweft-dsp-mutations-") as tmp:
    path=Path(tmp)
    shutil.copytree(root/"src",path/"src")
    shutil.copytree(root/"tests",path/"tests")
    (path/"Cargo.toml").write_text('[package]\nname="signalweft-dsp"\nversion="0.0.0"\nedition="2024"\n')
    env=dict(os.environ,CARGO_TARGET_DIR=str(path/"target"),CARGO_BUILD_JOBS="4",CARGO_PROFILE_DEV_DEBUG="0")
    cmd=["cargo","test","--offline","--lib","--test","properties","--quiet"]
    baseline=subprocess.run(cmd,cwd=path,env=env,capture_output=True,text=True,timeout=90)
    if baseline.returncode:raise SystemExit(baseline.stdout+baseline.stderr)
    killed=0
    for name,before,after,label in mutants:
        file=path/"src"/name; original=file.read_text()
        if original.count(before)!=1:raise SystemExit(f"Mutation anchor mismatch: {label}")
        try:
            file.write_text(original.replace(before,after,1))
            run=subprocess.run(cmd,cwd=path,env=env,capture_output=True,text=True,timeout=90)
            if run.returncode and "test result: FAILED" in run.stdout:
                killed+=1; print(f"KILLED {label}",flush=True)
            elif run.returncode:
                raise SystemExit(f"Mutant build failed (not a kill): {label}\n{run.stderr[-1800:]}")
            else: print(f"SURVIVED {label}",flush=True)
        finally:file.write_text(original)
    print(f"Killed {killed}/{len(mutants)} focused semantic mutants")
    if killed!=len(mutants):raise SystemExit(1)
