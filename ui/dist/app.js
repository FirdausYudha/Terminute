// Hearth spike frontend: xterm.js terminal over a configurable background layer.
// External module (CSP forbids inline scripts) importing vendored ESM (no CDN).
import { Terminal } from "./vendor/xterm.mjs";
import { FitAddon } from "./vendor/addon-fit.mjs";

async function loadConfig() {
  try {
    const r = await fetch("./config.json");
    if (r.ok) return await r.json();
  } catch (_) {
    /* fall back to defaults */
  }
  return {};
}

function applyBackground(cfg) {
  const bg = document.getElementById("bg");
  const b = cfg.background || {};
  if (b.image) bg.style.backgroundImage = `url("${b.image}")`;
  bg.style.opacity = b.opacity ?? 0.35;
  bg.style.filter = `blur(${b.blur ?? 0}px)`;
}

async function main() {
  const cfg = await loadConfig();
  applyBackground(cfg);

  const t = cfg.terminal || {};
  const term = new Terminal({
    fontFamily: t.fontFamily || "JetBrains Mono, Consolas, monospace",
    fontSize: t.fontSize || 14,
    cursorBlink: true,
    allowTransparency: true, // let the background layer show through
    theme: { background: "rgba(0,0,0,0)" },
  });
  const fit = new FitAddon();
  term.loadAddon(fit);
  term.open(document.getElementById("terminal"));
  fit.fit();

  term.writeln("Hearth spike — xterm.js terminal is live.");
  term.writeln("Background layer + resize work; russh connection wires in next.");
  term.write("\r\n$ ");

  // Local echo so the terminal is visibly interactive before SSH exists.
  term.onData((d) => {
    if (d === "\r") term.write("\r\n$ ");
    else if (d === "\u007f") term.write("\b \b");
    else term.write(d);
  });

  // Keep the terminal grid sized to the window.
  new ResizeObserver(() => fit.fit()).observe(document.getElementById("terminal"));
  window.addEventListener("resize", () => fit.fit());
}

main();
