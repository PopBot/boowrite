# Development

## Build it yourself

**1. Install the tools**

| Tool | Why | How |
|---|---|---|
| **Xcode command line tools** | Apple's compiler | `xcode-select --install` |
| **Rust** (1.94 or newer) | The app is written in it | [rustup.rs](https://rustup.rs) |
| **CMake and Node.js** | Build llama.cpp and the app bundle | `brew install cmake node` |

**2. Get the code**

```bash
git clone https://github.com/PopBot/boowrite.git
```

```bash
cd boowrite
```

**3. Build and install**

```bash
./scripts/build-mac.sh --install
```

The app downloads its own models. To run the model tests below, also get a copy in this folder (6.2 GB):

```bash
./scripts/get-models.sh
```

> **Your own builds** are not signed with BooWrite's certificate, so macOS asks for the permissions again after each one.

---

- [Build it yourself](#build-it-yourself)
- [Where things are](#where-things-are)
- [Everyday commands](#everyday-commands)
- [Test with real models](#test-with-real-models)
- [Common changes](#common-changes)
- [Swap a model](#swap-a-model)
- [Bringing it to Windows and Linux](#bringing-it-to-windows-and-linux)
- [Make a release](#make-a-release)
- [House rules](#house-rules)

---

## Where things are

| Folder | What |
|---|---|
| `crates/voice` | The logic. No windows, no Mac-only app code. Most tests are here. |
| `src-tauri` | The app itself. Mac-only code is in `src-tauri/src/mac`. |
| `ui` | The window and the pill. Plain HTML, CSS and JavaScript, with no build step. |
| `scripts` | Build, sign, package and install the app |
| `design/logo` | The logo and menu bar icons |
| `docs` | What you are reading |
| `models` | Downloaded models. Not in git. |

### Inside `crates/voice/src`

| File | Job |
|---|---|
| `trigger.rs` | Decides what a key press means: hold, double-tap, cancel |
| `recorder.rs` | The microphone |
| `scribe.rs`, `speech.rs` | Audio to text |
| `tidy.rs` | Plain rules: "um", repeats, "new line" |
| `polish.rs` | Runs the cleanup AI |
| `medium.txt`, `high.txt` | The AI's instructions for those levels |
| `check.rs` | Rejects AI text that changed your meaning |
| `cleanup.rs` | Puts the cleanup steps in order |
| `style.rs`, `fit.rs` | Formality, and fitting text to your sentence |
| `tags.rs` | Voice file tagging |
| `shortcut.rs` | Reads and checks shortcuts |
| `history.rs` | The history file |
| `download.rs` | Downloads and checks the models |

### Inside `src-tauri/src`

| File | Job |
|---|---|
| `main.rs` | Starts everything |
| `controller.rs` | Runs a dictation from start to finish |
| `writer.rs` | Cleans, saves and pastes |
| `ui.rs` | Menu bar, window and pill |
| `models.rs` | Which models are here, and downloading the rest |
| `commands.rs` | What the window can ask the app to do |
| `settings.rs`, `state.rs` | Your choices, and what the app is doing now |
| `hotkeys.rs` | Full shortcuts, such as Control + Option + V |
| `mac/` | Keys, pasting, permissions, sound and text near the cursor |

## Everyday commands

Run the tests. They need no models or microphone.

```bash
cargo test
```

Check for common mistakes:

```bash
cargo clippy --all-targets
```

Tidy the layout of the code:

```bash
cargo fmt
```

Build and install the app. Quit the running one first.

```bash
./scripts/build-mac.sh --install
```

> **Two tests are skipped on purpose.** They paste into whichever app is in front. Only run
> `cargo test -p boowrite -- --ignored` if you have read them first.

### Settings for testing

| Variable | What it does |
|---|---|
| `BOOWRITE_MIC` | Uses the microphone with this name |
| `BOOWRITE_MODELS` | Looks for models in this folder |

## Test with real models

These are small command line tools in `crates/voice/examples`.

**Score the cleanup.** Do this after any change to the rules, check, instructions or model.

```bash
cargo run --release -p voice --example clean -- models/cleanup/dictation-cleanup-4b.gguf crates/voice/tests/phrases/spoken.json
```

For High (or `medium`), add the bigger model and the level:

```bash
cargo run --release -p voice --example clean -- models/cleanup/dictation-cleanup-4b.gguf crates/voice/tests/phrases/high.json models/cleanup/qwen3.5-4b.gguf high
```

| Phrases | What they test | Last score |
|---|---|---:|
| `spoken.json` | Realistic speech | 26/26 |
| `no-punctuation.json` | No punctuation at all | 23/26 |
| `continuing.json` | Finishing a half-written sentence | 12/12 |
| `medium.json`, `high.json` | Rewording. `READ` lines are for you to judge. | |
| `tags.json` | File tags surviving the AI | 4/4 on Light |

**Turn a recording into text.** The `1` is the volume.

```bash
cargo run --release -p voice --example transcribe -- models/speech/parakeet-unified-en-0.6b-int8 1 recording.wav
```

There are two more: `dictate` times the wait after you let go, and `tag` runs speech all the way to a file tag. How to
run each one is written at the top of its file.

## Common changes

| To change | Edit | Then |
|---|---|---|
| A filler word or spoken command | `tidy.rs` | Add a test in the same file |
| How Medium or High writes | `medium.txt` or `high.txt` | Score the cleanup |
| What the safety check allows | `check.rs` | Add a test for the case, and score every phrase file |
| A default setting | `settings.rs` in `src-tauri`, or `shortcut.rs` for keys | |
| A new setting | `settings.rs`, `ui/main.html`, `ui/main.js` | Check light and dark colors |
| Which apps count as coding apps | `mac/context.rs` | |

**Found a bad cleanup?** Add the phrase to a file in `crates/voice/tests/phrases` first, so it stays fixed.

## Swap a model

### Cleanup

Any GGUF model that llama.cpp supports can be tried, but it must use the ChatML format (`<|im_start|>`), as Qwen
models do.

1. Put the file in `models/cleanup`.
2. Score it with the `clean` example above.
3. If it wins, change it in `crates/voice/src/download.rs` and `scripts/get-models.sh`. A test checks that they agree.
4. Add its license to `THIRD-PARTY.md`.

The Light model gets **no instructions**, because it was trained for this job. A general model there will do badly.

### Speech

`speech.rs` expects a NeMo transducer model in sherpa-onnx format: an encoder, decoder, joiner and tokens file. Another
kind of model needs changes there.

## Bringing it to Windows and Linux

**Today the app only builds on a Mac**, because `main.rs` always includes the `mac` folder.

| Part | State |
|---|---|
| `crates/voice` | Written to be shared, but never built on Windows or Linux |
| Graphics cards | Set to use Vulkan there, which covers NVIDIA and AMD. Not tested. Building it needs the Vulkan SDK. |
| `ui` | Can be shared |
| `src-tauri/src/mac` | Each system needs its own version |

What each system needs: watch the talk key, paste, read text near the cursor, ask for permissions, show the pill over
other windows, mute other sound, start at login, and list the system's shortcuts.

**Known limits:** Windows cannot paste into apps that run as administrator. On Linux, reading the talk key needs an access
rule, and Wayland needs extra work.

## Make a release

1. Change `version` in `Cargo.toml`, build once, and commit.
2. If a dependency changed, run `python3 scripts/make-notices.py` and commit.
3. Push a tag with the same number, such as `v0.1.0`.
4. Approve the **release** job on GitHub. It builds, signs and checks the app, and leaves a **draft** release.
5. Install the draft and test it. Then publish it.

Every release must be signed with the same certificate, or everybody loses their permissions. It is made once, with
`scripts/make-certificate.sh`.

## House rules

- **Never lose words.** Every failure must leave the text somewhere the person can get it.
- **Only the model download goes online.** No analytics, no cloud calls.
- **When in doubt, keep what was said.** Plain words beat a clever mistake.
- **Test rules without a model.** `cleanup::clean` takes the AI as a function, so tests can fake it.
- **Keep system code out of `crates/voice`.**
- **Write for people.** Messages in the app are short and say what to do next.
