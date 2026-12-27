//! Speech to text, fully on this computer.

use std::path::Path;

use anyhow::{Context, Result, ensure};
use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig};

pub struct Speech {
    recognizer: OfflineRecognizer,
}

impl Speech {
    /// Load the Parakeet model from a folder holding the encoder, decoder, joiner and tokens.
    pub fn load(folder: &Path) -> Result<Self> {
        let file = |name: &str| -> Result<Option<String>> {
            let path = folder.join(name);
            ensure!(path.is_file(), "speech model file is missing: {}", path.display());
            Ok(Some(path.to_str().context("the model path is not valid text")?.to_owned()))
        };
        let mut config = OfflineRecognizerConfig::default();
        config.model_config.transducer.encoder = file("encoder.int8.onnx")?;
        config.model_config.transducer.decoder = file("decoder.int8.onnx")?;
        config.model_config.transducer.joiner = file("joiner.int8.onnx")?;
        config.model_config.tokens = file("tokens.txt")?;
        config.model_config.model_type = Some("nemo_transducer".into());
        config.model_config.num_threads = threads();
        let recognizer =
            OfflineRecognizer::create(&config).context("the speech model could not be loaded")?;
        Ok(Self { recognizer })
    }

    /// Turn mono audio into text. Any sample rate works.
    pub fn transcribe(&self, rate: u32, samples: &[f32]) -> Result<String> {
        let stream = self.recognizer.create_stream();
        // Without a little silence at the end, the last word or full stop can go missing.
        // The engine accepts audio only once per stream, so it must be one piece.
        let mut audio = Vec::with_capacity(samples.len() + rate as usize / 2);
        audio.extend_from_slice(samples);
        audio.resize(samples.len() + rate as usize / 2, 0.0);
        stream.accept_waveform(rate as i32, &audio);
        self.recognizer.decode(&stream);
        let result = stream.get_result().context("the speech model gave no result")?;
        Ok(result.text.trim().to_owned())
    }
}

/// Use some cores, but leave room for the app you are dictating into.
fn threads() -> i32 {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    (cores / 2).clamp(2, 6) as i32
}
