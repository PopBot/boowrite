# Troubleshooting

**Start here:** open the app's **Home** page. It shows a tick next to each part that works.

To open it, click the ghost in the menu bar, press **Control + Option + Comma**, or open BooWrite from
Applications again.

- [Installing](#installing)
- [Building it yourself](#building-it-yourself)
- [Starting up](#starting-up)
- [Talking](#talking)
- [Text](#text)
- [Tagging files](#tagging-files)
- [See what went wrong](#see-what-went-wrong)

---

## Installing

| Problem | Fix |
|---|---|
| macOS says it cannot check BooWrite | Click **Done**. Then **System Settings → Privacy & Security**, scroll down, **Open Anyway**. |
| "BooWrite needs a Mac with Apple Silicon" | Intel Macs are not supported |
| "Quit BooWrite first" | Click the ghost in the menu bar, then **Quit BooWrite** |
| "This app was not signed by BooWrite" | Do not use that download. Please [report it](../SECURITY.md). |

### The AI models

| Problem | Fix |
|---|---|
| "The connection was lost" | Click **Try again**. It continues where it stopped. |
| "Not enough space" | Free up the amount it says, then try again |
| "The download was damaged" | Click **Try again**. It starts that model over. |
| "The download site did not give the file" | Try later. If it stays, open an issue. |
| "It could not be loaded" | Quit BooWrite, delete the `models` folder in its [data folder](SETTINGS.md#where-everything-is-kept), and download again |

## Building it yourself

| Problem | Fix |
|---|---|
| `Apple's compiler is missing` | Run `xcode-select --install` |
| `cmake` not found | Run `brew install cmake` |
| `npx: command not found` | Run `brew install node` |
| An error says it needs a newer `rustc` | Run `rustup update stable`. You need Rust 1.94 or newer. |
| `No BooWrite certificate found` | Only a note. The app still works. See the next section. |
| `Needs macOS …` | Run `cargo clean`, then build again |

## Starting up

### I can't find the app

It has no Dock icon at first. Look for the **ghost in the menu bar**.

If your menu bar is full, macOS may hide the ghost. Press **Control + Option + Comma**, then turn on
**General → Show in the Dock**.

### macOS keeps asking for permission, or Accessibility is on but not ticked

This happens when you build the app yourself, or go from your own build to a release. macOS sees it as a new app.

1. Quit BooWrite.
2. Open **System Settings → Privacy & Security**, and then [the right page for your macOS](INSTALL.md#step-2-accessibility).
3. Select BooWrite and remove it with the minus button.
4. Open BooWrite and allow it again.

### "Download the speech model first"

Open the **Home** page and click **Download**. You do not need to restart the app.

### The Accessibility step does not tick

| What you see | Fix |
|---|---|
| BooWrite is not on the **Accessibility** page | On macOS 27.3 or newer, the right page is **System & App Protection Override**. [See the steps](INSTALL.md#step-2-accessibility). |
| A BooWrite window that says **No Items** | You clicked **Choose Apps**. Remove BooWrite with **−**, add it again, and click **Override System Protections**. |
| macOS asks to **remove BooWrite** when you leave the page | Same cause and same fix. Removing it is safe. |
| It is in the list, but still not ticked | Quit BooWrite from the ghost menu, and open it again |

## Talking

| Problem | Try this |
|---|---|
| Holding Option does nothing | Check that **Accessibility** is ticked on the Home page. Hold the key **alone**, with no other key. |
| It starts, then cancels | You pressed another key or clicked. That counts as a normal shortcut. |
| Two apps react to Option | Quit Wispr Flow, or change the key on the **Shortcuts** page |
| A shortcut does nothing in a password box | macOS blocks many shortcuts there on purpose |
| "The microphone sent only silence" | Check that the microphone is allowed and not muted. Pick another one on the **Sound** page. |
| It uses the wrong microphone | Pick yours on the **Sound** page |
| The first word is missing | Wait for the start sound or the waveform before you talk |
| My music went quiet | Turn off **Sound → Mute other sound while you talk** |

## Text

| Problem | Try this |
|---|---|
| Nothing was typed | If you switched apps, it does not type. Press **Control + Option + V** to paste it. |
| The text is wrong | Open **History** and compare it with your exact words. If those are wrong too, it misheard you. |
| It changed my meaning | Use **Light**. Medium and High can shift details. |
| No cleanup happens | Check **AI cleanup** on the Home page. The model may be missing or still loading. |
| Medium and High act like Light | They need one more download. Open the **Writing** page and click **Download**. |
| It starts a new sentence in the middle of mine | That app does not share its text with macOS. Terminals never do. |
| The first dictation after a break is slow | macOS took the memory back, so the model is being read again |

## Tagging files

| Problem | Try this |
|---|---|
| "Tag" does nothing | Add your project on the **Coding** page. Tagging is off until you do. |
| It found no file | Files that git ignores are skipped. So are names with unusual characters. |
| It picked the wrong file | Say the folder first: "tag voice lib dot rs" |
| The path starts in the wrong place | Add the same folder that you open in your editor or terminal |

## See what went wrong

Quit the app, then start it from a terminal. Problems are printed there.

```bash
/Applications/BooWrite.app/Contents/MacOS/boowrite
```

macOS may treat this as the terminal asking, and ask for permissions for the terminal. You can say no and still see
messages about models, settings and history.

### Start with fresh settings

This keeps your history. See [The settings file](SETTINGS.md#the-settings-file).
