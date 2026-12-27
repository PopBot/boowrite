//! Play WAV files through the real scribe at live speed and time the wait after "release".
//! cargo run --release -p voice --example dictate -- <model folder> <file.wav>...
use std::{
    path::Path,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use voice::{
    scribe::{self, Command},
    speech::Speech,
};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let speech = Speech::load(Path::new(&args[0]))?;
    let (commands, inbox) = mpsc::channel();
    let (done, results) = mpsc::channel();
    thread::spawn(move || scribe::run(&speech, inbox, move |_, text| done.send(text).unwrap()));
    for file in &args[1..] {
        let wave = sherpa_onnx::Wave::read(file).expect("readable wav");
        let rate = wave.sample_rate() as u32;
        commands.send(Command::Begin { rate })?;
        for chunk in wave.samples().chunks(rate as usize / 50) {
            commands.send(Command::Audio(chunk.to_vec()))?;
            thread::sleep(Duration::from_millis(20));
        }
        let released = Instant::now();
        commands.send(Command::Finish { target: 0 })?;
        let text = results.recv()?;
        println!("wait after release {:?}: {text:?}", released.elapsed());
    }
    Ok(())
}
