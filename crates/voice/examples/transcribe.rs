//! cargo run --release -p voice --example transcribe -- <model folder> <gain> <file.wav>...
use std::{path::Path, time::Instant};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let gain: f32 = args[1].parse()?;
    let start = Instant::now();
    let speech = voice::speech::Speech::load(Path::new(&args[0]))?;
    println!("loaded in {:?}", start.elapsed());
    for file in &args[2..] {
        let wave = sherpa_onnx::Wave::read(file).expect("readable wav");
        // Round to 16-bit like a real microphone, so very quiet audio really loses detail.
        let samples: Vec<f32> = wave
            .samples()
            .iter()
            .map(|s| (s * gain * 32768.0).round().clamp(-32768.0, 32767.0) / 32768.0)
            .collect();
        let start = Instant::now();
        let text = speech.transcribe(wave.sample_rate() as u32, &samples)?;
        let seconds = samples.len() as f32 / wave.sample_rate() as f32;
        println!("{seconds:.1}s audio in {:?}: {text}", start.elapsed());
    }
    Ok(())
}
