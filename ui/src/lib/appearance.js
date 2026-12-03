import { writable, get } from "svelte/store";
import { api } from "./ipc.js";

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
  // Image is resolved asynchronously to a data URL (see applyBackgroundLayers);
  // this returns the rest of the layer styling.
  return {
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

// Cache the resolved data URL so slider/color tweaks don't re-read the file.
let bgCache = { path: null, url: null };

async function applyBackgroundLayers(b) {
  const css = backgroundCss(b);
  const bg = document.getElementById("bg");
  if (bg) {
    bg.style.backgroundSize = css.size;
    bg.style.backgroundRepeat = css.repeat;
    bg.style.backgroundPosition = css.position;
    bg.style.filter = `blur(${css.blur}px)`;
    let url = null;
    if (b.image) {
      if (bgCache.path === b.image) {
        url = bgCache.url;
      } else {
        url = await api.backgroundUrl(b.image).catch(() => null);
        bgCache = { path: b.image, url };
      }
      // Theme may have changed while awaiting; bail if the image moved on.
      const cur = get(theme);
      if (cur && cur.background && cur.background.image !== b.image) return;
    } else {
      bgCache = { path: null, url: null };
    }
    bg.style.backgroundImage = url ? `url("${url}")` : "none";
    bg.style.opacity = url ? css.opacity : 0;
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
