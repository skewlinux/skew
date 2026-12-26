import { initTerminal } from "./terminal.js";

const root = document.documentElement;
const workspace = document.querySelector(".hero");
const dock = workspace.querySelector(".dock");
const preferences = workspace.querySelector("#settings");
const wallpaper = workspace.querySelector("#wallpaper");
const inputs = [...preferences.querySelectorAll("input"), ...wallpaper.querySelectorAll("input")];
const systemMotion = matchMedia("(prefers-reduced-motion: reduce)");
const storageKey = "skew-desktop";
const windows = [...workspace.querySelectorAll("dialog")];
const stack = [];

function defaults() {
  for (const input of inputs) {
    input.checked = input.name === "reduce" ? systemMotion.matches : input.defaultChecked;
    if (input.type === "range") input.value = input.defaultValue;
  }
}

function applySettings() {
  const theme = wallpaper.querySelector(":checked").value;
  const size = preferences.querySelector("[name=size]").value;
  const reduce = preferences.querySelector("[name=reduce]").checked;
  const orbits = preferences.querySelector("[name=orbits]").checked;
  root.dataset.theme = theme;
  root.dataset.orbits = orbits ? "on" : "off";
  root.dataset.motion = reduce || systemMotion.matches ? "reduced" : "full";
  root.style.setProperty("--dock-size", size + "px");
  workspace.querySelector(".wall-label span").textContent = theme[0].toUpperCase() + theme.slice(1) + " Orbs";
  try {
    localStorage.setItem(storageKey, JSON.stringify({ theme, orbits, reduce, size }));
  } catch { /* The controls still work in private sessions. */ }
  layoutWindows();
  paintSky();
}

function loadSettings() {
  defaults();
  try {
    const saved = JSON.parse(localStorage.getItem(storageKey));
    for (const input of inputs) {
      const value = saved?.[input.name];
      if (input.type === "radio" && input.value === value) input.checked = true;
      if (input.type === "checkbox" && typeof value === "boolean") input.checked = value;
      if (input.type === "range" && typeof value === "string") input.value = value;
    }
  } catch { /* Ignore unavailable or malformed preferences. */ }
  applySettings();
}

for (const input of inputs) input.addEventListener("input", applySettings);
systemMotion.addEventListener("change", applySettings);
preferences.querySelector("[data-action=reset]").addEventListener("click", () => {
  defaults();
  applySettings();
});
workspace.addEventListener("theme", event => {
  const choice = inputs.find(input => input.name === "theme" && input.value === event.detail);
  if (choice) choice.click();
});

// Modeless windows keep the dock usable while several apps are open.
function launcher(app) {
  return dock.querySelector('[data-launch="' + app.id + '"]');
}

function position(app, left, top) {
  const edge = workspace.clientWidth * .02;
  const bar = document.querySelector(".site-header").offsetHeight;
  const bottom = dock.getBoundingClientRect().top - workspace.getBoundingClientRect().top - 12;
  const maxX = workspace.clientWidth - edge - app.offsetWidth;
  const maxY = bottom - app.offsetHeight;
  // Leave the glass bird visible beside the active window on wider screens.
  const start = workspace.clientWidth < 940 || app.id === "photos" ? .5 : .16;
  // Keep the wallpaper preview below the picker in portrait layouts.
  if (app === wallpaper && workspace.clientWidth < 740) top ??= bar + 6;
  app.style.left = Math.max(edge, Math.min(left ?? (maxX + edge) * start, maxX)) + "px";
  app.style.top = Math.max(bar, Math.min(top ?? (bar + maxY) / 2, maxY)) + "px";
}

function layoutWindows() {
  for (const app of stack) position(app);
}

function raise(app) {
  if (stack.at(-1) === app) return;
  if (stack.includes(app)) stack.splice(stack.indexOf(app), 1);
  stack.push(app);
  stack.forEach((item, index) => { item.style.zIndex = index + 1; });
}

function activate(app) {
  raise(app);
  (app.querySelector("#command") || app).focus({ preventScroll: true });
}

function openApp(name, toggle = false) {
  if (name === "guide") {
    location.href = "guide/";
    return;
  }
  const app = windows.find(item => item.id === name);
  if (!app) return;
  if (toggle && stack.at(-1) === app) return hideApp(app, true);
  if (!app.open) {
    const icon = launcher(app);
    icon.classList.add("running");
    icon.removeAttribute("data-minimized");
    icon.setAttribute("aria-expanded", "true");
    app.show();
    position(app);
  }
  activate(app);
}

function hideApp(app, minimize) {
  const icon = launcher(app);
  icon.classList.toggle("running", minimize);
  icon.toggleAttribute("data-minimized", minimize);
  icon.setAttribute("aria-expanded", "false");
  if (!minimize) {
    maximize(app, false);
  }
  stack.splice(stack.indexOf(app), 1);
  app.close();
  if (stack.length) activate(stack.at(-1));
  else icon.focus({ preventScroll: true });
}

function maximize(app, expand = !app.classList.contains("maximized")) {
  app.classList.toggle("maximized", expand);
  app.querySelector('[data-action="maximize"]').setAttribute("aria-label", expand ? "Restore" : "Maximize");
  position(app);
}

for (const button of workspace.querySelectorAll("[data-launch]")) {
  button.setAttribute("aria-haspopup", "dialog");
  button.setAttribute("aria-controls", button.dataset.launch);
  button.addEventListener("click", event => {
    if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    openApp(button.dataset.launch, dock.contains(button));
  });
}
workspace.addEventListener("launch", event => openApp(event.detail));
for (const app of windows) {
  const handle = app.querySelector(".titlebar");
  const icon = launcher(app);
  icon.setAttribute("aria-expanded", "false");
  app.addEventListener("focusin", () => raise(app));
  app.addEventListener("pointerdown", () => raise(app));
  handle.addEventListener("click", event => {
    const action = event.target.closest("button")?.dataset.action;
    if (action === "maximize") maximize(app);
    if (action === "close" || action === "minimize") hideApp(app, action === "minimize");
  });
  handle.addEventListener("dblclick", event => {
    if (!event.target.closest("button")) maximize(app);
  });
  handle.addEventListener("pointerdown", event => {
    if (event.target.closest("button") || event.button || app.classList.contains("maximized")) return;
    const dx = event.clientX - app.offsetLeft;
    const dy = event.clientY - app.offsetTop;
    handle.setPointerCapture(event.pointerId);
    handle.onpointermove = move => position(app, move.clientX - dx, move.clientY - dy);
    handle.onlostpointercapture = () => { handle.onpointermove = null; };
  });
}
new ResizeObserver(layoutWindows).observe(workspace);

const photos = workspace.querySelector("#photos");
const shots = [...document.querySelectorAll(".shots a")];
let current = 0;
function showPhoto(index) {
  if (!shots.length) return;
  current = (index + shots.length) % shots.length;
  const shot = shots[current];
  const image = photos.querySelector("img");
  image.src = shot.href;
  image.alt = shot.querySelector("img").alt;
  photos.querySelector(".original").href = shot.href;
  photos.querySelector(".stepper span").textContent = shot.previousElementSibling.textContent;
}
photos.querySelectorAll(".stepper button").forEach((button, index) => {
  button.addEventListener("click", () => showPhoto(current + (index ? 1 : -1)));
});
document.querySelectorAll(".shots input").forEach((radio, index) => {
  radio.addEventListener("change", () => showPhoto(index));
});
document.addEventListener("keydown", event => {
  const app = stack.at(-1);
  if (!app || workspace.getBoundingClientRect().bottom < 0 || event.isComposing) return;
  if (event.key === "Escape") {
    event.preventDefault();
    hideApp(app, false);
  } else if (app === photos) {
    if (event.key === "ArrowRight") showPhoto(current + 1);
    if (event.key === "ArrowLeft") showPhoto(current - 1);
  }
});
initTerminal(workspace.querySelector(".console"));

const menu = document.querySelector(".mobile-menu");
document.addEventListener("click", event => {
  if (!event.target.closest(".mobile-menu summary")) menu.open = false;
});

// A deterministic dust field, repainted only on resize or preference changes.
const canvas = workspace.querySelector("canvas");
const world = workspace.querySelector(".world");
function paintSky() {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const ratio = Math.min(2, devicePixelRatio);
  const w = canvas.clientWidth, h = canvas.clientHeight;
  canvas.width = w * ratio;
  canvas.height = h * ratio;
  ctx.scale(ratio, ratio);
  ctx.fillStyle = getComputedStyle(world).color;
  let seed = 41;
  const random = () => (seed = seed * 16807 % 2147483647) / 2147483647;
  for (let i = 0; i < w * h / 6600; i++) {
    const x = w * random(), y = h * random();
    ctx.globalAlpha = (.18 + .72 * random()) * (x < w * .46 ? .32 : 1);
    ctx.beginPath();
    ctx.arc(x, y, .35 + random() ** 3 * 1.15, 0, Math.PI * 2);
    ctx.fill();
  }
}
new ResizeObserver(paintSky).observe(canvas);
workspace.addEventListener("pointermove", event => {
  if (event.pointerType !== "mouse" || root.dataset.motion === "reduced" || event.buttons) return;
  const rect = workspace.getBoundingClientRect();
  const x = (event.clientX - rect.left) / rect.width - .5;
  const y = (event.clientY - rect.top) / rect.height - .5;
  world.style.translate = (x * 18) + "px " + (y * 14) + "px";
  canvas.style.translate = (-x * 24) + "px " + (-y * 24) + "px";
});
workspace.addEventListener("pointerleave", () => {
  world.style.translate = canvas.style.translate = "";
});
loadSettings();
