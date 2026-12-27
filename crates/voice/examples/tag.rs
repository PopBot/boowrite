//! Speech to tagged text, on real audio and a real project.
//! cargo run --release -p voice --example tag -- <speech folder> <cleanup.gguf> <project> <file.wav>...
use std::path::{Path, PathBuf};

use voice::{
    cleanup::{Taste, clean},
    fit::Surroundings,
    polish::Polisher,
    speech::Speech,
    tags::{self, Files},
};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (speech, ai) = (Speech::load(Path::new(&args[0]))?, Polisher::load(Path::new(&args[1]))?);
    let projects = [PathBuf::from(&args[2])];
    for file in &args[3..] {
        let wave = sherpa_onnx::Wave::read(file).expect("readable wav");
        let said = speech.transcribe(wave.sample_rate() as u32, wave.samples())?;
        let start = std::time::Instant::now();
        let files = Files::look(&projects, "");
        let (marked, tags) = tags::mark(&said, &files, false);
        let looked = start.elapsed();
        let text = clean(&marked, &Surroundings::default(), Taste::default(), &|_, text| {
            let new = ai.rewrite(None, text)?;
            anyhow::ensure!(tags::kept(text, &new), "a file tag was lost");
            Ok(new)
        });
        println!("heard: {said}\nwrote: {}   ({looked:?})\n", tags::expand(&text, &tags));
    }
    Ok(())
}
