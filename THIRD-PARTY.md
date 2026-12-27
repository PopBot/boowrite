# Other people's work

BooWrite itself is under the [MIT license](LICENSE). It is built on the projects below.

The full license texts are in [THIRD-PARTY-LICENSES.txt](src-tauri/THIRD-PARTY-LICENSES.txt). The app contains the
same file.

## In the app

| Part | Project | License |
|---|---|---|
| App window and menu | [Tauri](https://tauri.app) | MIT or Apache 2.0 |
| Speech engine | [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) | Apache 2.0 |
| Runs the speech model | [ONNX Runtime](https://github.com/microsoft/onnxruntime) | MIT |
| Cleanup engine | [llama.cpp](https://github.com/ggml-org/llama.cpp) | MIT |
| History file | [SQLite](https://sqlite.org) | Public domain |

Five parts are under the **MPL-2.0**, used unchanged. Their source code is on crates.io:

[cssparser 0.38.0](https://crates.io/crates/cssparser/0.38.0) ·
[cssparser-macros 0.7.1](https://crates.io/crates/cssparser-macros/0.7.1) ·
[dtoa-short 0.3.5](https://crates.io/crates/dtoa-short/0.3.5) ·
[option-ext 0.2.0](https://crates.io/crates/option-ext/0.2.0) ·
[selectors 0.41.0](https://crates.io/crates/selectors/0.41.0)

## AI models

These are **not** in the app or this repository. The app downloads them from their own publishers when you ask it to.

| Model | Used for | License |
|---|---|---|
| [NVIDIA Parakeet Unified EN 0.6B](https://huggingface.co/nvidia/parakeet-unified-en-0.6b), [converted by sherpa-onnx](https://huggingface.co/csukuangfj2/sherpa-onnx-nemo-parakeet-unified-en-0.6b-int8-non-streaming) | Speech to text | [NVIDIA Open Model License](https://www.nvidia.com/en-us/agreements/enterprise-software/nvidia-open-model-license/) |
| [Dictation Cleanup 4B](https://huggingface.co/hasanchadaram/dictation-cleanup-qwen3.5-4b-gguf) | Light cleanup | Apache 2.0 |
| [Qwen3.5 4B](https://huggingface.co/unsloth/Qwen3.5-4B-GGUF) | Medium and High cleanup | Apache 2.0 |

Licensed by NVIDIA Corporation under the NVIDIA Open Model License.

## Names

BooWrite is a personal project. It is not made or approved by any company named here.
