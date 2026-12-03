import { writable, get } from "svelte/store";
import { api, assetUrl } from "./ipc.js";

export const theme = writable(null);

// Open terminals register a restyle hook so colour/font changes apply live.
const termHooks = new Set();
export function registerTerminal(fn) {
  termHooks.add(fn);
  return () => termHooks.delete(fn);
}

/** xterm ITheme from our terminal palette. Background stays transparent so the
 *  workspace background shows through - that's the whole point. */
export function xtermTheme(tt) {
  const a = tt.ansi;
  return {
    background: "rgba(0,0,0,0)",
    foreground: tt.fg,
    cursor: tt.cursor,
    cursorAccent: tt.bg,
    selectionBackground: tt.selection,
    black: a[0], red: a[1], green: a[2], yellow: a[3],
    blue: a[4], magenta: a[5], cyan: a[6], white: a[7],
    brightBlack: a[8], brightRed: a[9], brightGreen: a[10], brightYellow: a[11],
    brightBlue: a[12], brightMagenta: a[13], brightCyan: a[14], brightWhite: a[15],
  };
}

export function backgroundCss(bg) {
  // Returns { image, overlays } the App applies to its layers.
  const img = bg.image ? assetUrl(bg.image) : null;
  return {
    image: img ? `url("${img}")` : "none",
    size: bg.fit === "tile" ? "auto" : bg.fit, // cover | contain | auto(tile)
    repeat: bg.fit === "tile" ? "repeat" : "no-repeat",
    position: (bg.position || "center").replace("-", " "),
    opacity: bg.opacity ?? 0.35,
    blur: bg.blur ?? 0,
    vignette: bg.vignette ?? 0,
    tint: bg.tint || { color: "#000000", strength: 0 },
  };
}

export function applyTheme(t) {
  if (!t) return;
  const r = document.documentElement.style;
  r.setProperty("--accent", t.ui.accent);
  r.setProperty("--panel", t.ui.panel);
  r.setProperty("--field", t.ui.field);
  r.setProperty("--border", t.ui.border);
  r.setProperty("--bar", t.ui.bar);
  r.setProperty("--fg", t.ui.fg);
  r.setProperty("--ui-font", t.ui_font);
  const sb = t.sidebar || {};
  const op = sb.opacity ?? 0.82;
  const dim = sb.dim ?? 0;
  const blur = sb.blur ?? 6;
  r.setProperty(
    "--sidebar-bg",
    `linear-gradient(rgba(0,0,0,${dim}),rgba(0,0,0,${dim})), rgba(14,16,24,${op})`,
  );
  r.setProperty("--sidebar-blur", `${blur}px`);
  document.body.style.background = t.ui.bg;
  document.body.style.backgroundAttachment = "fixed";
  applyBackgroundLayers(t.background);
  for (const fn of termHooks) fn(t);
}

function applyBackgroundLayers(b) {
  const css = backgroundCss(b);
  const bg = document.getElementById("bg");
  if (bg) {
    bg.style.backgroundImage = css.image;
    bg.style.backgroundSize = css.size;
    bg.style.backgroundRepeat = css.repeat;
    bg.style.backgroundPosition = css.position;
    bg.style.opacity = css.image === "none" ? 0 : css.opacity;
    bg.style.filter = `blur(${css.blur}px)`;
  }
  const tint = document.getElementById("tint");
  if (tint) {
    tint.style.background = css.tint.color;
    tint.style.opacity = css.tint.strength ?? 0;
  }
  const vig = document.getElementById("vignette");
  if (vig) {
    const v = css.vignette ?? 0;
    vig.style.background =
      v > 0
        ? `radial-gradient(ellipse at center, rgba(0,0,0,0) 52%, rgba(0,0,0,${Math.min(0.9, v)}) 100%)`
        : "none";
  }
}

export async function loadTheme() {
  const t = await api.themeGet();
  theme.set(t);
  applyTheme(t);
  return t;
}

let timer;
export function updateTheme(t) {
  theme.set(t);
  applyTheme(t);
  clearTimeout(timer);
  timer = setTimeout(() => api.themeSave(t).catch(() => {}), 350);
}

export const currentTheme = () => get(theme);
