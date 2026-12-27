# Model tests

Why BooWrite uses the models it does. Tested in December 2026 on one Mac with Apple Silicon and 64 GB of memory.

To try another model, see [Swap a model](DEVELOPMENT.md#swap-a-model).

## Speech models

Same publisher, same test method. Lower error is better.

| Model | Size | Errors (FLEURS) | Speed on a weak laptop CPU | Custom words |
|---|---:|---:|---:|---|
| **Parakeet Unified EN** ⭐ default | 731 MB | 3.99% | 14x real time | Yes |
| **Cohere Transcribe 2.0** (most accurate practical option) | 2.35 GB | 3.27% | 5x | Not listed |
| Cohere Transcribe 2.0 Nano (smallest) | 528 MB | 4.05% | 19x | Not listed |
| Qwen3-ASR 1.7B | 2.19 GB | 3.23% | 2.5x | Yes |
| Whisper Large v3 Turbo | 886 MB | 4.38% | 1.4x | Yes |

These sizes and scores are for another engine's files. Ours (sherpa-onnx, int8) is 663 MB.

**Checked on this Mac** with computer-generated voices:

- Got "In settings.rs, change the default hotkey…" exactly right.
- Still correct when the volume was turned down to 0.1%.
- A whispering voice worked, except for the first word.
- Short sentences take 0.3 to 0.6 s. A 2 minute 19 second dictation took 0.9 s after release, because it is transcribed while you talk.
- Uses about 1.3 GB of memory.

**Takeaway:** Whisper is no longer the best choice. Parakeet is more accurate here, smaller and about 10 times faster on a CPU.

## Cleanup models

52 scored phrases in two rounds. Round 1 had no punctuation. Round 2 used new phrases that look like real speech-engine output.

| Model | Download | Round 1 | Round 2 | Typical time |
|---|---:|---:|---:|---:|
| **Dictation Cleanup 4B** ⭐ default | 2.78 GB | 22/26 | 25/26 | 0.24 s |
| **Utter 1.7B** (smaller option) | 1.42 GB | 24/26 | 24/26 | 0.3 to 0.4 s |
| Qwen3.5 4B (general) | 2.74 GB | 21/26 | 25/26 | 0.65 s |
| SpeakoFlow Mini 0.8B (removed) | 0.83 GB | 3/26 | 20/26 | 0.14 s |

- **The top three are too close to call on score alone.** 52 phrases is a small test.
- **SpeakoFlow's round 1 is not a fair score.** It expects punctuation to be added before it runs.
- All top three get "3pm actually 4pm at the library no the park" right.

**Why Dictation 4B is the default**

- Fastest of the three.
- It handled both long, messy dictations correctly. Utter left a contradiction in one.
- Its mistakes are easy to catch. It sometimes *answers* a question instead of typing it.
- Utter's mistakes are harder to catch. It once dropped "rename the function".

**Two-layer safety**

1. **Plain code first:** fillers, repeated words, spoken "new line". Instant and predictable.
2. **AI second, then a check.** If the AI adds words you never said or drops too many, we paste the plain-code version instead.

**Other lessons from the test**

- Adding our own instructions to the trained model made it **riskier**. The score barely moved (23/26), but in one version it dropped "do not refactor anything else". So we use it exactly as it was trained.
- **Formality is mostly capitals and punctuation**, so plain code can do it. No AI needed.
- **Medium needs the general Qwen model.** The dictation model dropped details such as "ten minutes". If a rewording fails the check, Medium falls back to Light.

## How cleanup scores now

| Test set | Result (Light) |
|---|---:|
| Realistic speech | 26/26 |
| No punctuation at all | 23/26 |
| Continuing a half-written sentence | 12/12 |

These are the phrases used while building, so real speech will do worse. They are in `crates/voice/tests/phrases`.

- **Medium can shift small details.** In a test, "every second or so" became "every few seconds".
- **High** also fixes misheard words ("poll request"), reorders, shortens and makes lists.
- **Each "not" must keep its subject.** An early version of High turned "we can't launch before the 14th" into "launch on
  or before the 14th". The check now catches that.

## Sources

- Speech: [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx), [benchmark source](https://huggingface.co/handy-computer)
- Cleanup: [Dictation Cleanup 4B](https://huggingface.co/hasanchadaram/dictation-cleanup-qwen3.5-4b-gguf), [Utter](https://huggingface.co/hpal007/utter-dictation-cleanup-GGUF), [Qwen3.5 4B](https://huggingface.co/unsloth/Qwen3.5-4B-GGUF), [SpeakoFlow Mini](https://huggingface.co/SpeakoFlow/speakoflow-mini)
