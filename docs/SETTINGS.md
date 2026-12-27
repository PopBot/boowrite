# Settings

Every choice you can make, and what it starts as.

**To open the settings:** click the ghost in the menu bar, then **Settings**. Or press **Control + Option + Comma**.

Changes work right away. There is no Save button.

- [Writing](#writing)
- [Shortcuts](#shortcuts)
- [Sound](#sound)
- [Coding](#coding)
- [General](#general)
- [Where everything is kept](#where-everything-is-kept)
- [The settings file](#the-settings-file)
- [For testing](#for-testing)

---

## Writing

**How much should it fix?** Also in the ghost menu, under **Cleanup**.

| Level | What it does | Download | Memory while dictating |
|---|---|---:|---:|
| **None** | Exactly what you say | 3.4 GB (Light) | About 1.3 GB |
| **Light** ⭐ | Fixes mistakes, never rewords on purpose | 3.4 GB (Light) | About 4 GB |
| **Medium** | Also rewords to be clearer and shorter | 6.2 GB (Everything) | About 7 GB |
| **High** | Rewrites heavily: grammar, order, lists | 6.2 GB (Everything) | About 7 GB |

⭐ = what it starts as.

Medium and High can change small details, so read important text before you send it. Without their download, they work
like Light.

**How formal should it look?** Also in the ghost menu, under **Formality**. It only changes capitals and punctuation, and
does nothing on None.

| Choice | Example |
|---|---|
| **Formal** ⭐ | Hi, are you free at 4? I can call you. |
| **Casual** | Hi are you free at 4? I can call you |
| **Very casual** | hi are you free at 4? i can call you |

## Shortcuts

| Shortcut | Starts as | What it does |
|---|---|---|
| **Hold to talk** | Option | Hold it, speak, let go. Double-tap for hands-free. |
| **Hands-free** | Not set | Press to start, press again to finish |
| **Paste last transcript** | Control + Option + V | Types your last dictation again |
| **Open settings** | Control + Option + Comma | Opens this window from anywhere |

**To change one:** click **Change**, and press the new keys. **Esc** stops without changing. The ✕ removes a shortcut.

**Which side?** If your talk key is one key such as Option, you can use only the left or right one. The other stays free
for typing.

| Rule | Why |
|---|---|
| Only **Hold to talk** can be a key such as Option by itself | The others need a normal key too |
| Other shortcuts need Control, Option or Command, or an F-key | Otherwise they would go off while you type |
| **Esc** cannot be chosen | It cancels a dictation |
| Command + C and other everyday ones are refused | Nearly every app uses them |

You also get a warning when macOS already uses a shortcut. It cannot see the shortcuts of most other apps.

## Sound

| Setting | Starts as | What it does |
|---|---|---|
| **Microphone** | Automatic | Uses your Mac's own choice, and skips pretend microphones such as BlackHole. If you pick one and unplug it, another is used until it is back. |
| **Start and stop sounds** | On | Short tones, so you know it is listening |
| **Mute other sound while you talk** | Off | Music and videos go quiet, then come back |

## Coding

For Claude Code, Cursor, VS Code, JetBrains and similar tools. Say "tag settings dot rs", and it types
`@src/settings.rs`.

| Setting | Starts as | What it does |
|---|---|---|
| **Your projects** | Empty, so tagging is off | The folders to look in. Add the same folder that you open in your editor or terminal. |
| **Tag without saying "tag"** | Off | In coding apps, any full file name you say becomes a link |

Only file **names** are read, never what is inside. Files that git ignores are skipped.

## General

| Setting | Starts as | What it does |
|---|---|---|
| **Colors** | Automatic | Light, dark, or the same as your Mac |
| **Start with the computer** | Off | Opens BooWrite when you sign in |
| **Always show the pill** | On | When off, the small bar on screen only shows while you dictate |
| **Show in the Dock** | Off | Handy if your menu bar is full |

## Where everything is kept

One folder on your Mac:

```
~/Library/Application Support/io.github.popbot.boowrite
```

To open it in Finder:

```bash
open ~/Library/Application\ Support/io.github.popbot.boowrite
```

| File | What |
|---|---|
| `settings.json` | Your choices. It appears after your first change. |
| `history.db` | Every dictation, as text. Audio is never saved. |
| `models/` | The AI models |

**Start with the computer** is not in there, because macOS keeps that one.

- **Moving to a new Mac?** Install BooWrite there, quit it, and copy this whole folder. Then allow the permissions again.
- **The history is not encrypted.** Anyone who can open your files can read it. See [Privacy](HOW-IT-WORKS.md#privacy).

## The settings file

You never need this. It is here for backups, and for setting up several Macs the same way.

**Quit BooWrite before you change it.** It is only read when the app starts. This is the whole file, with every setting as
it starts:

```json
{
  "writing": { "level": "light", "formality": "formal" },
  "shortcuts": {
    "talk": "Alt",
    "handsFree": null,
    "pasteLast": "Control+Alt+KeyV",
    "openSettings": "Control+Alt+Comma"
  },
  "microphone": null,
  "sounds": true,
  "muteOthers": false,
  "alwaysShowPill": true,
  "showInDock": false,
  "theme": "system",
  "projects": [],
  "tagEveryFile": false
}
```

| Setting | What you can write |
|---|---|
| `writing.level` | `none`, `light`, `medium`, `high` |
| `writing.formality` | `formal`, `casual`, `very-casual` |
| `shortcuts` | Keys joined with `+`, or `null` for none. **Option is `Alt`, and Command is `Super`.** Add `Left` or `Right` for one side: `AltRight`. Normal keys look like `KeyV`, `Digit1`, `F5`, `Space`, `ArrowUp`. |
| `microphone` | The name as shown on the **Sound** page, or `null` for automatic |
| `theme` | `system`, `light`, `dark` |
| `projects` | Full folder paths: `["/Users/you/code/my-app"]` |
| The others | `true` or `false` |

- **You can leave things out.** What is missing uses its starting value.
- ⚠️ **One mistake resets everything.** If the file cannot be read, BooWrite uses the starting values, and your next change
  replaces the file. So keep a copy.

**Back to the start:** quit BooWrite and move the file away. This keeps your history.

```bash
mv ~/Library/Application\ Support/io.github.popbot.boowrite/settings.json ~/Desktop/
```

## For testing

These only work when you start BooWrite from a terminal:

| Variable | What it does |
|---|---|
| `BOOWRITE_MODELS` | Keeps the models in this folder instead |
| `BOOWRITE_MIC` | Uses the microphone with this name |

```bash
BOOWRITE_MODELS=/Volumes/Big/models /Applications/BooWrite.app/Contents/MacOS/boowrite
```
