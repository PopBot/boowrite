# Install and set up

**In short:** install the app → allow two things → download the AI models → talk.

- [Before you start](#before-you-start)
- [Install it](#install-it)
- [Set it up](#set-it-up)
- [Update it](#update-it)
- [Remove it](#remove-it)

Changing how it works comes after this: see [Settings](SETTINGS.md).

---

## Before you start

| You need | Details |
|---|---|
| **A Mac with Apple Silicon** | M1 or newer. Check with **Apple menu → About This Mac**: it says "Apple M…". |
| **macOS 13 or newer** | Tested on macOS 27 |
| **Free disk space** | 6 GB for Light cleanup, 9 GB for everything |
| **Memory** | While dictating, BooWrite uses about 4 GB on Light, and 7 GB on Medium or High. Only tested on a Mac with 64 GB. |
| **Internet** | Only to install, and to download the AI models once |

## Install it

> **There is no release yet.** Until version 0.1.0 is out, only **way 3** works.

| Way | Best if | Takes |
|---|---|---|
| [1. One command](#1-one-command) | You are fine with pasting a line in Terminal | One step |
| [2. By hand](#2-by-hand) | You prefer clicking | A few more steps, because of a macOS warning |
| [3. Build it yourself](#3-build-it-yourself) | You want to change the code, or trust only what you built | Tools to install first |

### 1. One command

Open the **Terminal** app, paste this, and press Return:

```bash
curl -fsSL https://raw.githubusercontent.com/PopBot/boowrite/main/scripts/install.sh | bash
```

It downloads the newest version, checks that it is whole and signed by BooWrite, and puts it in Applications. It never
asks for your password. You can [read the script](../scripts/install.sh) first.

Now open **BooWrite** from Applications, and go to [Set it up](#set-it-up).

### 2. By hand

1. Download **BooWrite.dmg** from the [newest release](https://github.com/PopBot/boowrite/releases/latest).
2. Open it, and drag **BooWrite** onto **Applications**.
3. Open BooWrite from Applications. macOS says it cannot check the app. Click **Done**.
4. Open **System Settings → Privacy & Security** and scroll down.
5. Next to the message about BooWrite, click **Open Anyway**, and confirm.

You only do this once.

> **Why the warning?** Apple only checks apps from developers who pay it every year. BooWrite is free and does not. It is
> signed with its own certificate instead, and all its code is here to read.

**Want to check the download yourself?** Also get **SHA256SUMS** from the same page, then run this. It should say `OK`.

```bash
cd ~/Downloads && shasum -a 256 -c SHA256SUMS
```

### 3. Build it yourself

**First, the tools:**

| Tool | Why | How |
|---|---|---|
| **Xcode command line tools** | Apple's compiler | `xcode-select --install` |
| **Rust** (1.94 or newer) | The app is written in it | [rustup.rs](https://rustup.rs) |
| **CMake and Node.js** | Build the cleanup engine and the app | `brew install cmake node` ([Homebrew](https://brew.sh)) |

**Then, one at a time:**

```bash
git clone https://github.com/PopBot/boowrite.git
```

```bash
cd boowrite
```

```bash
./scripts/build-mac.sh --install
```

This builds BooWrite and puts it in Applications. The first build takes a few minutes. There is no macOS warning, because
nothing was downloaded as an app.

> **"No BooWrite certificate found" is fine.** It only means macOS asks for the permissions again after each build. What to
> do then: [Troubleshooting](TROUBLESHOOTING.md#macos-keeps-asking-for-permission-or-accessibility-is-on-but-not-ticked).

## Set it up

Open BooWrite. The **Home** page has four steps, and ticks each one when it is done.

<p align="center"><img src="images/home.png" alt="The Home page with its four steps, and the choice between the Light and Everything downloads" width="620"></p>

### Step 1: Microphone

Click **Allow**, then **Allow** again when macOS asks.

It only listens while you dictate.

### Step 2: Accessibility

1. Click **Open Settings**.
2. Switch on **BooWrite** in the list. macOS may ask for your password or fingerprint.
3. Go back to BooWrite. The step ticks itself.

It needs this to notice your shortcut, paste your words, and read the sentence you are in the middle of.

### Steps 3 and 4: the AI models

Pick one, and click **Download**:

| Choice | Size | You get |
|---|---:|---|
| **Light** | 3.4 GB | The None and Light [cleanup levels](SETTINGS.md#writing). Best to start with. |
| **Everything** | 6.2 GB | All four levels |

- You can close the window. The download goes on.
- **Stopped, or lost the connection?** Click the button again. It continues where it stopped.
- **Took Light, and want more later?** Choose Medium or High on the **Writing** page, and it offers the rest.

### Try it

1. Click the **Try it here** box on the Home page.
2. Hold **Option**, and say something.
3. Let go. Your words appear.

It works the same in other apps. The app itself lives in the **menu bar**: look for the ghost.

### Good to do next

| Do this | Where |
|---|---|
| Start BooWrite when you sign in | **General → Start with the computer** |
| Pick another key, or only the left or right one | **Shortcuts** |
| Add your code folders, to tag files by voice | **Coding** |
| Quit Wispr Flow, if you have it. Both may react to Option. | Its own menu |

Every choice is explained in [Settings](SETTINGS.md). If something does not work, see
[Troubleshooting](TROUBLESHOOTING.md).

### On a Mac without internet

Set up BooWrite on another Mac first. Then copy the `models` folder from its
[data folder](SETTINGS.md#where-everything-is-kept) to the same place on this one.

## Update it

1. Click the ghost in the menu bar, then **Quit BooWrite**.
2. Install it again, the same way as before. If you built it yourself, run `git pull` first.

Your settings, history and models stay. So do your permissions, unless you build it yourself.

BooWrite does not check for updates. To hear about them, choose **Watch → Custom → Releases** on
[GitHub](https://github.com/PopBot/boowrite).

**Need a certain version?** Put its number in this line:

```bash
curl -fsSL https://raw.githubusercontent.com/PopBot/boowrite/main/scripts/install.sh | BOOWRITE_FROM=https://github.com/PopBot/boowrite/releases/download/v0.1.0 bash
```

## Remove it

1. If it is on, switch off **General → Start with the computer**.
2. Click the ghost in the menu bar, then **Quit BooWrite**.
3. Move **BooWrite** from Applications to the Trash.

That leaves your data, so you can come back later. To remove the rest too:

**The models, settings and history.** ⚠️ This deletes every saved dictation, and cannot be undone.

```bash
rm -rf ~/Library/Application\ Support/io.github.popbot.boowrite
```

**Small leftovers from macOS:**

```bash
rm -rf ~/Library/Caches/io.github.popbot.boowrite ~/Library/WebKit/io.github.popbot.boowrite ~/Library/Preferences/io.github.popbot.boowrite.plist
```

**The permissions:**

```bash
tccutil reset All io.github.popbot.boowrite
```
