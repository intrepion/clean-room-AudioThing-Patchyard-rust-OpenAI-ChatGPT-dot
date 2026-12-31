use signalweft_dsp::Voice;
use std::{hint::black_box, time::Instant};

fn main() {
    let mut voice = Voice::new(48000).unwrap();
    assert!(voice.set_gain(0.1));
    let mut buffer = [0.0; 128];
    let repetitions = 100_000;
    let start = Instant::now();
    for _ in 0..repetitions {
        voice.render(black_box(&mut buffer));
        black_box(&buffer);
    }
    println!(
        "{} samples in {:.3} ms; block size {}",
        repetitions * buffer.len(),
        start.elapsed().as_secs_f64() * 1000.0,
        buffer.len()
    );
}
