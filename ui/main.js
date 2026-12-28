const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (selector, from = document) => from.querySelector(selector);
const $$ = (selector, from = document) => [...from.querySelectorAll(selector)];

let settings;

function say(message) {
  $("#message").textContent = message ?? "";
  $("#message").hidden = !message;
}

/** Ask the app to do something. Problems are shown at the top of the page. */
async function ask(command, details) {
  try {
    const answer = await invoke(command, details);
    say();
    return answer;
  } catch (problem) {
    say(String(problem));
  }
}

// Pages

function open(page) {
  stopListening();
  $$("main > section").forEach((section) => section.classList.toggle("open", section.id === page));
  $$("nav button").forEach((button) => {
    if (button.dataset.page === page) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  });
  $("main").scrollTop = 0;
  if (page === "history") loadHistory();
  if (page === "sound") showMicrophones();
}
$("nav").addEventListener("click", ({ target }) => target.dataset.page && open(target.dataset.page));

// Settings

const EXAMPLES = {
  none: "“Um, let's meet at 3, actually 4.” → Um, let's meet at 3, actually 4.",
  light: "“Um, let's meet at 3, actually 4.” → Let's meet at 4.",
  medium: "“I was thinking that maybe we could meet at 4 instead?” → Could we meet at 4 instead?",
  high: "Fixes grammar, misheard words and order, shortens, and makes lists. It can change small details, so check important text.",
  formal: "Hi, are you free at 4? I can call you.",
  casual: "Hi are you free at 4? I can call you",
  "very-casual": "hi are you free at 4? i can call you",
};

const SWITCHES = ["sounds", "muteOthers", "alwaysShowPill", "showInDock", "tagEveryFile"];

async function change(update) {
  const next = structuredClone(settings);
  update(next);
  await ask("change_settings", { settings: next });
}

async function show(next) {
  settings = next;
  $(`#level input[value="${settings.writing.level}"]`).checked = true;
  $(`#formality input[value="${settings.writing.formality}"]`).checked = true;
  $("#level-example").textContent = EXAMPLES[settings.writing.level];
  $("#formality-example").textContent = EXAMPLES[settings.writing.formality];
  $(`#theme input[value="${settings.theme}"]`).checked = true;
  for (const name of SWITCHES) {
    $(`#${name}`).checked = settings[name];
  }
  showProjects();
  await showShortcuts();
}

$("#level").addEventListener("change", ({ target }) => change((s) => (s.writing.level = target.value)));
$("#formality").addEventListener("change", ({ target }) => change((s) => (s.writing.formality = target.value)));
$("#theme").addEventListener("change", ({ target }) => change((s) => (s.theme = target.value)));
for (const name of SWITCHES) {
  $(`#${name}`).addEventListener("change", ({ target }) => change((s) => (s[name] = target.checked)));
}
$("#login").addEventListener("change", async ({ target }) => {
  await ask("start_at_login", { on: target.checked });
  target.checked = await invoke("starts_at_login");
});

// Projects

function showProjects() {
  const rows = settings.projects.map((folder) => {
    const row = document.createElement("div");
    const words = document.createElement("span");
    words.append(make("b", folder.split("/").at(-1)), folder);
    const remove = act("✕", () => change((s) => (s.projects = s.projects.filter((p) => p !== folder))));
    remove.setAttribute("aria-label", `Remove ${folder}`);
    row.append(words, remove);
    return row;
  });
  $("#projects").replaceChildren(...(rows.length ? rows : [make("p", "No folders yet, so tagging is off.")]));
}
$("#add-project").addEventListener("click", async () => {
  const folder = await ask("pick_folder");
  if (folder && !settings.projects.includes(folder)) await change((s) => s.projects.push(folder));
});

// Microphone

async function showMicrophones() {
  const found = await ask("microphones");
  if (!found) return;
  const list = $("#input");
  const option = (value, text) => new Option(text, value, false, value === (settings.microphone ?? ""));
  const all = found.all.map(({ name, software }) => option(name, software ? `${name} (software)` : name));
  const missing = settings.microphone && !found.all.some(({ name }) => name === settings.microphone);
  if (missing) all.push(option(settings.microphone, `${settings.microphone} (not connected)`));
  list.replaceChildren(option("", "Automatic"), ...all);
  const automatic = found.automatic ? `Now using ${found.automatic}.` : "No microphone found.";
  $("#input-note").textContent = settings.microphone && !missing ? "" : automatic;
}
$("#input").addEventListener("change", async ({ target }) => {
  await change((s) => (s.microphone = target.value || null));
  showMicrophones();
});

// Shortcuts

let listening;
const MODIFIERS = { Control: "Control", Alt: "Alt", Shift: "Shift", Meta: "Super" };

const label = (shortcut) => (shortcut ? invoke("shortcut_label", { shortcut }) : "");

async function showShortcuts() {
  for (const row of $$(".shortcut")) {
    const shortcut = settings.shortcuts[row.dataset.purpose];
    $("kbd", row).textContent = await label(shortcut);
    $(".clear", row).hidden = row.dataset.purpose === "talk";
    $(".clear", row).style.visibility = shortcut ? "" : "hidden";
  }
  const talk = settings.shortcuts.talk ?? "";
  $$(".talk-key").forEach((key) => (key.textContent = $('[data-purpose="talk"] kbd').textContent));
  // Left or right only makes sense for one modifier on its own.
  const single = talk.match(/^(Control|Alt|Shift|Super)(Left|Right)?$/);
  $("#side-row").hidden = !single;
  if (single) $("#side").value = single[2] ?? "";
}

function note(row, text, bad) {
  $(".note", row).textContent = text ?? "";
  $(".note", row).classList.toggle("bad", Boolean(bad));
}

async function use(row, shortcut) {
  const purpose = row.dataset.purpose;
  const verdict = await ask("check_shortcut", { purpose, shortcut });
  if (!verdict) return;
  note(row, verdict.why, verdict.kind === "no");
  if (verdict.kind !== "no") await change((s) => (s.shortcuts[purpose] = shortcut));
}

async function listenFor(row) {
  await stopListening();
  listening = { row, held: [] };
  await invoke("pause_shortcuts", { on: true });
  row.classList.add("listening");
  note(row, "Press the keys now. Esc cancels.");
  $("kbd", row).textContent = "…";
}

async function stopListening() {
  if (!listening) return;
  const { row } = listening;
  listening = undefined;
  row.classList.remove("listening");
  note(row);
  await invoke("pause_shortcuts", { on: false });
  await showShortcuts();
}

async function finish(shortcut) {
  const { row } = listening;
  await stopListening();
  await use(row, shortcut);
}

window.addEventListener("keydown", (event) => {
  if (!listening) return;
  event.preventDefault();
  event.stopPropagation();
  if (event.repeat) return;
  const modifier = MODIFIERS[event.key];
  if (modifier) {
    if (!listening.held.includes(modifier)) listening.held.push(modifier);
    label(listening.held.join("+")).then((text) => listening && ($("kbd", listening.row).textContent = text));
  } else if (event.code === "Escape" && !listening.held.length) {
    stopListening();
  } else if (event.code) {
    finish([...listening.held, event.code].join("+"));
  }
}, true);

window.addEventListener("keyup", (event) => {
  if (listening?.held.length && MODIFIERS[event.key]) finish(listening.held.join("+"));
}, true);
window.addEventListener("blur", stopListening);

$("#shortcuts").addEventListener("click", ({ target }) => {
  const row = target.closest(".shortcut");
  if (target.matches(".change")) listenFor(row);
  if (target.matches(".clear")) {
    note(row);
    change((s) => (s.shortcuts[row.dataset.purpose] = null));
  }
});
$("#side").addEventListener("change", ({ target }) => {
  const talk = settings.shortcuts.talk.replace(/(Left|Right)$/, "");
  use($('[data-purpose="talk"]'), talk + target.value);
});

// History

let oldest;
let lastDay;
const day = new Intl.DateTimeFormat(undefined, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
const time = new Intl.DateTimeFormat(undefined, { timeStyle: "short" });

function make(tag, text, name) {
  const element = document.createElement(tag);
  element.textContent = text;
  if (name) element.className = name;
  return element;
}

function act(text, action) {
  const button = make("button", text, "quiet");
  button.type = "button";
  button.addEventListener("click", () => action(button));
  return button;
}

async function copyText(button, text) {
  if ((await ask("copy", { text })) === undefined) return;
  const before = button.textContent;
  button.textContent = "Copied";
  setTimeout(() => (button.textContent = before), 1200);
}

function entry({ id, at, app, said, written }) {
  const article = document.createElement("article");
  const spoken = make("p", said, "said");
  spoken.hidden = true;
  const footer = document.createElement("footer");
  footer.append(
    make("span", [time.format(at), app].filter(Boolean).join(" · ")),
    act("Copy", (button) => copyText(button, spoken.hidden ? written : said)),
    act("As spoken", (button) => {
      spoken.hidden = !spoken.hidden;
      button.textContent = spoken.hidden ? "As spoken" : "Hide spoken";
    }),
    act("Delete", async () => {
      await ask("delete_history", { id });
      loadHistory();
    }),
  );
  article.append(make("p", written), spoken, footer);
  return article;
}

async function loadHistory(older = false) {
  const search = $("#search").value;
  const found = await ask("history", { search, before: older ? oldest : null });
  if (!found || search !== $("#search").value) return;
  if (!older) {
    $("#entries").replaceChildren();
    lastDay = undefined;
  }
  for (const item of found) {
    const today = day.format(item.at);
    if (today !== lastDay) $("#entries").append(make("h2", (lastDay = today)));
    $("#entries").append(entry(item));
  }
  oldest = found.at(-1)?.id;
  $("#more").hidden = found.length < 50;
  if (!older && !found.length) {
    $("#entries").append(make("p", search ? "Nothing matches that." : "Your dictations will appear here."));
  }
  $("#delete-all").hidden = !older && !found.length && !search;
}
$("#search").addEventListener("input", () => loadHistory());
$("#more").addEventListener("click", () => loadHistory(true));

// Deleting everything needs a second click.
let sure;
$("#delete-all").addEventListener("click", async ({ target }) => {
  clearTimeout(sure);
  if (target.dataset.sure) {
    await ask("delete_history", { id: null });
    $("#search").value = "";
    loadHistory();
  } else {
    target.dataset.sure = "yes";
    target.textContent = "Really delete everything?";
    sure = setTimeout(calm, 4000);
    return;
  }
  calm();
});
function calm() {
  delete $("#delete-all").dataset.sure;
  $("#delete-all").textContent = "Delete all";
}

// Home

$("#microphone button").addEventListener("click", () => invoke("ask_microphone"));
$("#accessibility button").addEventListener("click", () => {
  $("#accessibility .note").hidden = false;
  invoke("ask_accessibility");
});

function mark(id, number, state) {
  $(`#${id}`).className = state;
  $(`#${id} .mark`).textContent = state === "done" ? "✓" : number;
}

function engine(id, number, { state, why }, failed) {
  mark(id, number, { ready: "done", failed: "failed" }[state] ?? "");
  $(`#${id} .words`).textContent = {
    ready: "Ready.",
    loading: "Loading…",
    off: "Off. You get exactly what you say.",
    missing: "Not downloaded yet.",
    failed: `${failed} ${why}`,
  }[state];
}

const gigabytes = (bytes) => (bytes / 1e9).toFixed(1);

/** Offer what is missing, and show how a download is going. */
function showDownload({ models, download }) {
  const { state, done, total, why } = download;
  const going = state === "fetching" || state === "checking";
  const ready = models.speech && models.light;
  const progress = state === "checking"
    ? "Checking the download…"
    : `${gigabytes(done)} of ${gigabytes(total)} GB. You can close this window.`;
  const again = state === "failed" ? "Try again" : "Download";

  $("#download").hidden = ready && !going;
  $("#download .choose").hidden = going;
  $("#download .going").hidden = !going;
  $("#download .why").textContent = why ?? "";
  $("#download .get").textContent = again;
  if (going) {
    $("#download progress").value = total ? done / total : 0;
    $("#download .words").textContent = progress;
  }

  const rewords = ["medium", "high"].includes(settings?.writing.level);
  $("#extra").hidden = !ready || models.general || !rewords;
  $("#extra .words").textContent = going
    ? progress
    : `${why ?? ""} Medium and High need one more download (2.7 GB). Until then, they work like Light.`.trim();
  $("#extra .get").hidden = going;
  $("#extra .get").textContent = again;
  $("#extra .stop").hidden = !going;
}

async function getModels(everything) {
  await ask("download_models", { everything });
  showStatus(await invoke("status"));
}
$("#download .get").addEventListener("click", () => getModels($("#pack input:checked").value === "everything"));
$("#extra .get").addEventListener("click", () => getModels(true));
$$(".stop").forEach((button) => button.addEventListener("click", () => invoke("stop_download")));

function showStatus(status) {
  const microphone = status.microphone === "allowed";
  mark("microphone", 1, microphone ? "done" : "");
  $("#microphone button").hidden = microphone;
  $("#microphone button").textContent = status.microphone === "denied" ? "Open Settings" : "Allow";
  mark("accessibility", 2, status.accessibility ? "done" : "");
  document.body.classList.toggle("renamed", status.accessibilityRenamed);
  $("#accessibility button").hidden = status.accessibility;
  if (status.accessibility) $("#accessibility .note").hidden = true;
  engine("speech", 3, status.speech, "It could not be loaded.");
  engine("cleanup", 4, status.cleanup, "It could not be loaded, so only simple fixes work.");
  showDownload(status);
  $("#clash").hidden = !status.clash;
  $("#clash").textContent = `${status.clash} is running. If it uses the same key, both apps will type.`;
}

async function watchStatus() {
  if (!document.hidden) showStatus(await invoke("status"));
  setTimeout(watchStatus, 700);
}

listen("settings", ({ payload }) => show(payload));
listen("page", ({ payload }) => open(payload));
listen("history", () => $("#history").classList.contains("open") && loadHistory());

open("home");
invoke("settings").then(show);
invoke("starts_at_login").then((on) => ($("#login").checked = on));
watchStatus();
