// Capture terminal content as an "authentic" code screenshot (CodeSnap-style).
// Renders the current selection (or the visible screen) with its ANSI colours
// to a PNG, with or without a styled card background, then saves via a dialog.
import { getTerm } from "./terminals.js";
import { currentTheme } from "./appearance.js";
import { api } from "./ipc.js";

function cellColor(cell, tt) {
  try {
    if (cell.isFgRGB()) {
      const c = cell.getFgColor() & 0xffffff;
      return "#" + c.toString(16).padStart(6, "0");
    }
    if (cell.isFgPalette()) {
      const i = cell.getFgColor();
      if (i < 16 && tt.ansi && tt.ansi[i]) return tt.ansi[i];
    }
  } catch (_) {}
  return tt.fg || "#e8e8ea";
}

function rowRange(term) {
  const buf = term.buffer.active;
  const sel = term.getSelectionPosition?.();
  if (sel && sel.start && sel.end && sel.end.y >= sel.start.y) {
    return { buf, startY: sel.start.y, endY: sel.end.y };
  }
  return { buf, startY: buf.viewportY, endY: buf.viewportY + term.rows - 1 };
}

function roundRect(ctx, x, y, w, h, r) {
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.arcTo(x + w, y, x + w, y + h, r);
  ctx.arcTo(x + w, y + h, x, y + h, r);
  ctx.arcTo(x, y + h, x, y, r);
  ctx.arcTo(x, y, x + w, y, r);
  ctx.closePath();
}

export async function captureCode(withBg, sessionId) {
  const term = getTerm(sessionId);
  if (!term) return { ok: false, reason: "No active terminal." };

  const theme = currentTheme() || {};
  const tt = theme.terminal || {};
  const font = tt.font_family || "JetBrains Mono, Consolas, monospace";
  const fontSize = tt.font_size || 14;
  const lineH = Math.round(fontSize * 1.5);

  const { buf, startY, endY } = rowRange(term);
  const cols = term.cols;

  // Gather non-empty lines as arrays of { ch, color }, trimming trailing blanks.
  const meas = document.createElement("canvas").getContext("2d");
  meas.font = `${fontSize}px ${font}`;
  const charW = meas.measureText("M").width || fontSize * 0.6;

  const rows = [];
  const cellRef = buf.getNullCell ? buf.getNullCell() : undefined;
  for (let y = startY; y <= endY; y++) {
    const line = buf.getLine(y);
    if (!line) { rows.push([]); continue; }
    const cells = [];
    let lastNonSpace = -1;
    for (let x = 0; x < cols; x++) {
      const cell = line.getCell(x, cellRef);
      const ch = cell ? cell.getChars() : "";
      if (ch && ch !== " ") lastNonSpace = x;
      cells.push({ ch, color: cell ? cellColor(cell, tt) : tt.fg });
    }
    rows.push(cells.slice(0, lastNonSpace + 1));
  }
  while (rows.length && rows[rows.length - 1].length === 0) rows.pop();
  if (!rows.length) return { ok: false, reason: "Nothing to capture." };

  const pad = withBg ? 28 : 14;
  const headerH = withBg ? 34 : 0;
  const margin = withBg ? 40 : 0;
  const cardW = Math.ceil(cols * charW) + pad * 2;
  const cardH = headerH + pad * 2 + rows.length * lineH;
  const W = cardW + margin * 2;
  const H = cardH + margin * 2;

  const dpr = Math.max(2, window.devicePixelRatio || 1);
  const canvas = document.createElement("canvas");
  canvas.width = Math.ceil(W * dpr);
  canvas.height = Math.ceil(H * dpr);
  const ctx = canvas.getContext("2d");
  ctx.scale(dpr, dpr);

  const cx = margin, cy = margin;
  if (withBg) {
    const g = ctx.createLinearGradient(0, 0, W, H);
    g.addColorStop(0, "#1b2a4a");
    g.addColorStop(1, "#0a1026");
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, W, H);
    roundRect(ctx, cx, cy, cardW, cardH, 12);
    ctx.fillStyle = theme.ui?.panel || "#1c1c26";
    ctx.fill();
    ["#ff5f57", "#febc2e", "#28c840"].forEach((c, i) => {
      ctx.beginPath();
      ctx.arc(cx + 18 + i * 18, cy + 17, 6, 0, Math.PI * 2);
      ctx.fillStyle = c;
      ctx.fill();
    });
  }

  ctx.font = `${fontSize}px ${font}`;
  ctx.textBaseline = "top";
  const tx = cx + pad;
  let ty = cy + headerH + pad;
  for (const cells of rows) {
    for (let x = 0; x < cells.length; x++) {
      const { ch, color } = cells[x];
      if (ch && ch !== " ") {
        ctx.fillStyle = color;
        ctx.fillText(ch, tx + x * charW, ty);
      }
    }
    ty += lineH;
  }

  const blob = await new Promise((res) => canvas.toBlob(res, "image/png"));
  const bytes = Array.from(new Uint8Array(await blob.arrayBuffer()));
  const path = await api.captureSave(bytes);
  return { ok: !!path, path };
}
