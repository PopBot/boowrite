//! The AI step: a small language model that fixes dictated text, fully on this computer.

use std::{num::NonZeroU32, path::Path, sync::OnceLock};

use anyhow::{Context, Result, anyhow, ensure};
use llama_cpp_2::{
    context::params::LlamaContextParams,
    llama_backend::LlamaBackend,
    llama_batch::LlamaBatch,
    model::{LlamaModel, params::LlamaModelParams},
    sampling::LlamaSampler,
};

use crate::cleanup::Level;

const CONTEXT: u32 = 4096;

/// What to tell the general model. The light model was trained for its job and works best with no
/// instructions.
pub fn instructions(level: Level) -> Option<&'static str> {
    match level {
        Level::None | Level::Light => None,
        Level::Medium => Some(include_str!("medium.txt")),
        Level::High => Some(include_str!("high.txt")),
    }
}

pub struct Polisher {
    model: LlamaModel,
}

fn backend() -> Result<&'static LlamaBackend> {
    static BACKEND: OnceLock<Option<LlamaBackend>> = OnceLock::new();
    BACKEND
        .get_or_init(|| {
            let mut backend = LlamaBackend::init().ok()?;
            backend.void_logs();
            Some(backend)
        })
        .as_ref()
        .context("the AI engine could not start")
}

impl Polisher {
    pub fn load(file: &Path) -> Result<Self> {
        ensure!(file.is_file(), "cleanup model file is missing: {}", file.display());
        let params = LlamaModelParams::default().with_n_gpu_layers(999);
        let model = LlamaModel::load_from_file(backend()?, file, &params)
            .map_err(|error| anyhow!("the cleanup model could not be loaded: {error}"))?;
        Ok(Self { model })
    }

    /// Ask the model for its version of `text`. Always gives the same answer for the same text.
    pub fn rewrite(&self, instructions: Option<&str>, text: &str) -> Result<String> {
        let vocab = self.model.vocab();
        let plain = |text: &str| vocab.tokenize(text.as_bytes(), false, false);
        let markup = |text: &str| vocab.tokenize(text.as_bytes(), false, true);
        // Your words are added as plain text, so they can never act as chat markup.
        let mut tokens = vec![];
        if let Some(instructions) = instructions {
            tokens.extend(markup("<|im_start|>system\n"));
            tokens.extend(plain(instructions));
            tokens.extend(markup("<|im_end|>\n"));
        }
        tokens.extend(markup("<|im_start|>user\n"));
        let spoken = plain(text);
        // Cleaned text is about as long as what you said. Much longer means something went wrong.
        let longest = spoken.len() * 3 / 2 + 48;
        tokens.extend(spoken);
        tokens.extend(markup("<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n"));
        ensure!(tokens.len() + longest < CONTEXT as usize, "the text is too long for one step");

        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(CONTEXT))
            .with_n_batch(CONTEXT);
        let mut context = self.model.new_context(backend()?, params)?;
        let mut batch = LlamaBatch::new(CONTEXT as usize, 1);
        batch.add_sequence(&tokens, 0, false)?;
        context.decode(&mut batch)?;

        let mut sampler = LlamaSampler::greedy();
        let mut written = vec![];
        for position in (tokens.len() as i32..).take(longest) {
            let token = sampler.sample(&context, batch.n_tokens() - 1);
            if vocab.is_eog(token) {
                return Ok(String::from_utf8(written)?.trim().to_owned());
            }
            written.extend(vocab.token_to_piece(token, false, None));
            batch.clear();
            batch.add(token, position, &[0], true)?;
            context.decode(&mut batch)?;
        }
        Err(anyhow!("the cleanup model did not stop"))
    }
}
