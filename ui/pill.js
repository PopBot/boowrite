const { listen } = window.__TAURI__.event;
const pill = document.getElementById("pill");
const words = document.getElementById("words");

const COUNT = 13;
const bars = Array.from({ length: COUNT }, (_, n) => {
  const bar = document.createElement("i");
  bar.style.setProperty("--n", n);
  document.getElementById("bars").append(bar);
  return bar;
});

// New sound enters in the middle and travels outward.
let recent = Array(COUNT).fill(0);
function draw() {
  const middle = (COUNT - 1) / 2;
  bars.forEach((bar, n) => {
    const distance = Math.abs(n - middle);
    const height = recent[distance] * (1 - distance / (COUNT * 0.8));
    bar.style.transform = `scaleY(${Math.max(0.15, height)})`;
  });
}

listen("mood", ({ payload }) => {
  pill.dataset.mood = payload.kind;
  pill.dataset.handsFree = payload.kind === "listening" && payload.detail.handsFree;
  words.textContent = payload.kind === "problem" ? payload.detail : "";
  recent = recent.fill(0);
  if (payload.kind === "listening") draw();
  else bars.forEach((bar) => (bar.style.transform = ""));
});

listen("level", ({ payload }) => {
  if (pill.dataset.mood !== "listening") return;
  recent = [payload, ...recent.slice(0, COUNT - 1)];
  draw();
});

const showSettings = ({ alwaysShowPill }) => (pill.dataset.hide = !alwaysShowPill);
listen("settings", ({ payload }) => showSettings(payload));
window.__TAURI__.core.invoke("settings").then(showSettings);
