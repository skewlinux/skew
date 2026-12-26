const apps = ["desktop", "photos", "settings", "wallpaper", "guide"];
const themes = ["amber", "ocean", "sage", "lavender", "rose"];

// A local preview. Only known apps and colors can leave this simulated shell.
export function initTerminal(root) {
  const log = root.querySelector(".history");
  const form = root.querySelector("form");
  const input = form.querySelector("input");
  const commands = [];
  let cursor = 0;
  let draft = "";

  function line(text, prefix = "", parent = log) {
    const row = document.createElement("div");
    if (prefix) {
      const label = document.createElement("strong");
      label.textContent = prefix;
      row.append(label);
    }
    row.append(text);
    parent.append(row);
  }

  function fastfetch() {
    const block = document.createElement("div");
    block.className = "fastfetch";
    const bird = document.createElement("img");
    bird.src = new URL("./brand/skew-bird.svg", import.meta.url).href;
    bird.alt = "";
    const info = document.createElement("div");
    line("Skew Linux", "OS       ", info);
    line("Debian 13", "Base     ", info);
    line("Wayland", "Session  ", info);
    line("Skew Shell", "Desktop  ", info);
    block.append(bird, info);
    log.append(block);
  }

  function run(command) {
    const [name, ...args] = command.toLowerCase().split(/\s+/);
    const value = args.join(" ");
    switch (name) {
      case "clear": return log.replaceChildren();
      case "fastfetch": return fastfetch();
      case "whoami": return line("guest");
      case "pwd": return line("/home/guest");
      case "ls": return line(apps.join("  "));
      case "help":
        line("ls · pwd · whoami · fastfetch · clear", "Shell  ");
        line(apps.join(", "), "open <app>       ");
        line(themes.join(", "), "wallpaper <hue>  ");
        return line("Use ↑ and ↓ to recall commands.");
      case "open":
      case "wallpaper": {
        const launch = name === "open";
        const options = launch ? apps : themes;
        if (!options.includes(value)) {
          return line(options.join(" | "), `Usage: ${name} `);
        }
        line(launch ? `Opening ${value}…` : `Wallpaper set to ${value}.`);
        root.dispatchEvent(new CustomEvent(launch ? "launch" : "theme", { bubbles: true, detail: value }));
        return;
      }
      default: line("Unknown command. Type help to see what’s available.");
    }
  }

  form.addEventListener("submit", event => {
    event.preventDefault();
    const command = input.value.trim();
    if (!command) return;
    if (command !== commands.at(-1)) commands.push(command);
    if (commands.length > 100) commands.shift();
    cursor = commands.length;
    draft = input.value = "";
    line(command, form.querySelector("label").textContent + " ");
    run(command);
    while (log.childElementCount > 300) log.firstElementChild.remove();
    log.scrollTop = log.scrollHeight;
    root.scrollTop = root.scrollHeight;
  });

  input.addEventListener("keydown", event => {
    if (event.isComposing || !["ArrowUp", "ArrowDown"].includes(event.key)) return;
    event.preventDefault();
    if (cursor === commands.length) draft = input.value;
    const step = event.key === "ArrowUp" ? -1 : 1;
    cursor = Math.max(0, Math.min(commands.length, cursor + step));
    input.value = commands[cursor] ?? draft;
  });

  line("Local terminal preview", "Skew Linux  ·  ");
  fastfetch();
  line("Try “wallpaper ocean” or type “help” for commands.");
}
