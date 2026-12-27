# How it works

**In one line:** record → speech to text → clean up → check → paste.

All of it happens on your computer.

- [One dictation, step by step](#one-dictation-step-by-step)
- [The parts](#the-parts)
- [What runs at the same time](#what-runs-at-the-same-time)
- [The talk key](#the-talk-key)
- [Cleanup and the safety check](#cleanup-and-the-safety-check)
- [File tagging](#file-tagging)
- [Pasting](#pasting)
- [Speed and memory](#speed-and-memory)
- [Privacy](#privacy)

---

## One dictation, step by step

```mermaid
flowchart TD
    key["Hold Option"] --> mic["Record the microphone"]
    mic --> speech["Speech to text<br/>Parakeet"]
    speech --> tags["Find tagged files<br/>only if you say 'tag'"]
    tags --> tidy["Plain rules<br/>remove 'um' and repeats"]
    tidy --> ai["Cleanup AI"]
    ai --> check{"Same meaning?"}
    check -- yes --> polish["Formality, then fit<br/>to your sentence"]
    check -- no --> down["Try a gentler level,<br/>or keep your words"]
    down --> polish
    polish --> history[("Save to history")]
    history --> paste["Paste at your cursor"]
```

**Long dictations are not slow.** After about 25 seconds, the app starts turning finished parts into text while you
are still talking. It cuts at pauses.

With cleanup set to **None**, the rules, AI, check and formality steps are skipped.

## The parts

```mermaid
flowchart TB
    subgraph app["BooWrite"]
        ui["<b>ui/</b><br/>Window and pill<br/>HTML, CSS, JavaScript"]
        tauri["<b>src-tauri/</b><br/>The app: menu, settings, windows<br/>and everything Mac-only"]
        voice["<b>crates/voice/</b><br/>The logic: recording, speech,<br/>cleanup, checks, tags, history"]
    end
    ui <--> tauri
    tauri --> voice
    tauri --> mac["macOS<br/>keys, paste, permissions"]
    voice --> sherpa["sherpa-onnx<br/>speech, on the processor"]
    voice --> llama["llama.cpp<br/>cleanup, on the graphics chip"]
    voice --> sqlite[("SQLite<br/>history.db")]
```

`crates/voice` contains no Mac-only app code. It is meant to be reused as is on Windows and Linux.

### The models

| Job | Model | Loaded |
|---|---|---|
| Speech to text | Parakeet Unified EN 0.6B | Always |
| Light cleanup | Dictation Cleanup 4B | On every level except None |
| Medium and High cleanup | Qwen3.5 4B | Only on those two levels |

Each model is one download. The app only uses it after its checksum matches, so a broken download is never loaded. If the
connection drops, it continues where it stopped.

## What runs at the same time

Each job has its own thread, so a slow step never blocks the next key press. They talk by sending messages.

```mermaid
sequenceDiagram
    participant K as Keys
    participant C as Controller
    participant S as Scribe (speech)
    participant W as Writer (cleanup)
    K->>C: Option held
    C->>S: Begin
    Note over C,S: Audio flows while you talk
    K->>C: Option released
    C->>S: Finish, for this app
    S->>W: The words you said
    W->>W: Tag, clean, check, save
    W->>C: Done
    W->>W: Paste, if you are still in that app
```

| Thread | File | Job |
|---|---|---|
| Keys | `src-tauri/src/mac/keys.rs` | Listens for the talk key. It can only listen, so it can't block your typing. |
| Controller | `src-tauri/src/controller.rs` | Starts and stops recording, updates the pill, reports problems |
| Scribe | `crates/voice/src/scribe.rs` | Turns audio into text |
| Writer | `src-tauri/src/writer.rs` | Cleans, saves and pastes, one dictation at a time |

## The talk key

Option is also used for normal shortcuts, so the app has to tell the difference.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Held: Option down
    Held --> Recording: held alone for 0.12 s
    Held --> Ignored: another key pressed
    Recording --> Idle: let go (finish)
    Held --> Tapped: let go quickly
    Tapped --> HandsFree: second tap
    Tapped --> Idle: nothing for 0.4 s
    HandsFree --> Idle: tap once (finish)
    Recording --> Idle: Esc (cancel)
    HandsFree --> Idle: Esc (cancel)
```

This is a simplified picture. The exact rules and times are in `crates/voice/src/trigger.rs`.

## Cleanup and the safety check

There are three layers, from predictable to smart:

1. **Plain rules** (`tidy.rs`) remove "um", doubled words, and turn "new line" into a line break.
2. **The AI** (`polish.rs`) handles what needs judgement: corrections, punctuation, lists, rewording.
3. **The check** (`check.rs`) compares the AI's text with what you said.

The check rejects the AI's version when it finds things like:

- Too many new words, or too many of yours missing
- A "not" that disappeared or moved
- An answer to your question instead of the question

A rejected version steps down:

```mermaid
flowchart LR
    high["High"] -- rejected --> medium["Medium"]
    medium -- rejected --> light["Light"]
    light -- rejected --> own["Your own words,<br/>with plain rules only"]
```

The check is not perfect. **Medium and High can still shift small details**, so read important text before you send it.
Your exact words are always in the History.

### Continuing a sentence

If your cursor is in the middle of a sentence, the AI sees the start of it. So "Can you" plus "send it" ends in a
question mark. This only works in apps that share their text with macOS, and it is off in terminals.

## File tagging

```mermaid
flowchart LR
    said["'tag settings dot rs'"] --> find["Find the real file<br/>in your projects"]
    find --> short["Short mark<br/>@settings.rs"]
    short --> ai["Cleanup AI"]
    ai --> full["Full path<br/>@src/settings.rs"]
```

- The AI only sees the short mark. If it loses or changes one, its version is thrown away.
- Files that git ignores are skipped.
- If two files share a name, say a folder first. Otherwise it picks the project in the window title, then the newest file.
- Names with hidden or unusual characters are skipped, because they could act as commands in a terminal.

## Pasting

1. Save what is on your clipboard, in every format.
2. Put the new text there, marked as private so clipboard managers can skip it.
3. Check that you are still in the same app. If not, nothing is typed.
4. Press Command + V.
5. Put your old clipboard back after 0.7 seconds.

Nothing is lost if this fails. Use **Control + Option + V**, the ghost menu or the History page.

## Speed and memory

Measured on one Mac with Apple Silicon and 64 GB of memory. Yours will differ.

| | Result |
|---|---:|
| Speech to text, short sentence | 0.2 to 0.6 s |
| Light cleanup, typical | 0.3 s |
| High cleanup, typical dictation | 1 to 2.5 s |
| 2 min 19 s dictation, wait after letting go | 0.9 s, before cleanup |

| Memory | Amount |
|---|---:|
| Idle, on Light | about 1 GB |
| Dictating, on Light | about 4 GB |
| Dictating, on Medium or High | about 6.7 GB |

The cleanup model is read straight from its file, so macOS can take that memory back when you are not dictating.

## Privacy

| Question | Answer |
|---|---|
| Does anything go online? | **Only the download of the AI models**, when you press Download. They come from Hugging Face, which sees your internet address, as any website does. Your voice and text are never sent. |
| Is my voice saved? | **No.** Audio is only held in memory until it becomes text. |
| Is my text saved? | **Yes**, on your computer, until you delete it. Both the clean and the exact version, with the app's name and the time. |
| Is the history encrypted? | **No.** Turn on FileVault to protect your whole disk. |
| Does deleting really delete? | The text is overwritten in the file. Backups, such as Time Machine, may still have it. |
| What does it read on my screen? | Up to 600 characters before the cursor and 40 after, once per dictation. It is not saved. |
| Does it read passwords? | **No.** Password fields are never read. What you dictate into one is not saved in the history. |
| Does it read my code? | **No.** Only file names, in folders you add. |
