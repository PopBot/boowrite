<p align="center">
  <img src="design/logo/app-icon.svg" alt="BooWrite logo: a small ghost with a sound wave for a mouth" width="160">
</p>

<h1 align="center">BooWrite</h1>

<p align="center">
  <b>Hold a key, talk, and clean text appears at your cursor.</b><br>
  Free, unlimited, and fully on your own computer.
</p>

<p align="center">
  <a href="#get-started">Get started</a> ·
  <a href="#use-it">Use it</a> ·
  <a href="docs/HOW-IT-WORKS.md">How it works</a> ·
  <a href="docs/TROUBLESHOOTING.md">Troubleshooting</a> ·
  <a href="docs/DEVELOPMENT.md">Development</a>
</p>

---

## What it does

You say:

> Um, can you send me the the report by Thursday, no, Friday

It types:

> Can you send me the report by Friday?

- **Works in most apps.** It pastes at your cursor.
- **Fixes as you go.** It removes "um", follows your corrections, and adds punctuation and lists.
- **Checks the AI.** If the AI changes your meaning too much, a gentler version or your own words are used instead.
- **Keeps a history.** Both the clean text and exactly what you said.
- **Tags files by voice.** "Tag settings dot rs" becomes `@src/settings.rs`.
- **Private.** Your voice and text never leave your computer. No account, no cloud. It only goes online to download the AI
  models, when you ask it to.

It understands **English only**.

## What it runs on

| System | Status |
|---|---|
| **Mac with Apple Silicon** (M1 or newer) | ✅ Tested on macOS 27. Built for 13 and newer. |
| Mac with Intel | ❌ No |
| Windows and Linux | 🔜 Maybe later |

**You need about:**

| | Light cleanup | Medium or High cleanup |
|---|---:|---:|
| **Free disk space** | 6 GB | 9 GB |
| **Memory while dictating** | 4 GB | 7 GB |

When idle on Light, it settles at about 1 GB of memory.

## Get started

### 1. Install it

**The quick way.** Paste this in the Terminal app:

```bash
curl -fsSL https://raw.githubusercontent.com/PopBot/boowrite/main/scripts/install.sh | bash
```

It downloads the newest version, checks it, and puts it in Applications. You can [read the script](scripts/install.sh)
first.

**Or by hand:**

1. Download **BooWrite.dmg** from the [newest release](https://github.com/PopBot/boowrite/releases/latest).
2. Open it, and drag BooWrite to Applications.
3. Open BooWrite. macOS says it cannot check the app. Click **Done**.
4. Go to **System Settings → Privacy & Security**, scroll down, and click **Open Anyway**.

> **Why the warning?** Apple only checks apps from developers who pay it every year. BooWrite is free and does not. It is
> signed with its own certificate instead, and all its code is here to read.

### 2. Follow the Home page

It ticks each step when it is done:

| Step | Why |
|---|---|
| **Microphone** | To hear you. It only listens while you dictate. |
| **Accessibility** | To notice your shortcut, paste, and read the sentence you are in the middle of. |
| **AI models** | Click **Download**. Light is 3.4 GB. Everything is 6.2 GB. |

Then use the **Try it here** box on the same page.

Stuck? See [Troubleshooting](docs/TROUBLESHOOTING.md).

## Use it

| Do this | To |
|---|---|
| Hold **Option** | Talk. Let go to finish. |
| Double-tap **Option** | Go hands-free. Tap once to finish. |
| Press **Esc** | Cancel |
| Press **Control + Option + V** | Paste the last dictation again |
| Press **Control + Option + Comma** | Open settings |

You can change all of these on the **Shortcuts** page, except Esc.

One dictation can last up to **20 minutes**.

> **Do you also use Wispr Flow?** Quit it or change its key, because both can react to Option.

### Choose how much it fixes

Set **Cleanup** on the **Writing** page, or from the ghost in the menu bar.

| Level | What it does |
|---|---|
| **None** | Exactly what you say |
| **Light** (default) | Fixes mistakes, never rewords on purpose |
| **Medium** | Also rewords to be clearer and shorter |
| **High** | Rewrites heavily: grammar, order, lists. Takes a little longer. |

**Formality** is separate. It only changes capitals and punctuation: Formal, Casual or Very casual.

### Say these to control the layout

| Say | Get |
|---|---|
| "New line" | A line break |
| "New paragraph" | A blank line |
| "3pm, actually 4pm" | 4pm |

### Tag files by voice

For Claude Code, Cursor, VS Code, JetBrains and similar tools.

1. Open the **Coding** page.
2. Add the project folder you open in your editor or terminal.
3. Say "tag" and a file name.

| You say | It types |
|---|---|
| "Tag settings dot rs" | `@src/settings.rs` |
| "Tag voice lib dot rs" | `@crates/voice/src/lib.rs` |

If no file matches, your words stay as words. Only file **names** are read, never what is inside.

## Your data

Everything is in one folder:

```
~/Library/Application Support/io.github.popbot.boowrite
```

| File | What |
|---|---|
| `settings.json` | Your choices |
| `history.db` | Every dictation, as text. Audio is never saved. |
| `models/` | The AI models |

The history is kept until you delete it, and it is **not encrypted**. Anyone who can open your files can read it.
More in [How it works](docs/HOW-IT-WORKS.md#privacy).

## Update or remove it

**Update:** quit BooWrite from the ghost menu, then install it again the same way. Your settings, history, models and
permissions stay.

**Remove:** quit it, then delete the app from Applications and the data folder above. That also deletes your history.

## More documentation

| Document | Read it to |
|---|---|
| [How it works](docs/HOW-IT-WORKS.md) | See the parts, with diagrams |
| [Troubleshooting](docs/TROUBLESHOOTING.md) | Fix a problem |
| [Development](docs/DEVELOPMENT.md) | Build it yourself, change the code, or run tests |
| [Model tests](docs/MODELS.md) | See how the AI models were chosen |
| [Contributing](CONTRIBUTING.md) | Report a problem or send a change |
| [Security](SECURITY.md) | Report a security problem |

## Built with

| Part | Project | License |
|---|---|---|
| App window and menu | [Tauri](https://tauri.app) | MIT or Apache 2.0 |
| Speech engine | [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) | Apache 2.0 |
| Speech model | [NVIDIA Parakeet Unified EN 0.6B](https://huggingface.co/nvidia/parakeet-unified-en-0.6b) | NVIDIA Open Model License |
| Cleanup engine | [llama.cpp](https://github.com/ggml-org/llama.cpp) | MIT |
| Light cleanup model | [Dictation Cleanup 4B](https://huggingface.co/hasanchadaram/dictation-cleanup-qwen3.5-4b-gguf) | Apache 2.0 |
| Medium and High cleanup model | [Qwen3.5 4B](https://huggingface.co/unsloth/Qwen3.5-4B-GGUF) | Apache 2.0 |

BooWrite is under the [MIT license](LICENSE). The rest is listed in [Other people's work](THIRD-PARTY.md).

It is a personal project, not an official product of any company named here.
