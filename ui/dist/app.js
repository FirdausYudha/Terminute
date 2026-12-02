// Terminute spike frontend: xterm.js terminal over a configurable background,
// bridged to the Rust SSH backend over Tauri IPC.
import { Terminal } from "./vendor/xterm.mjs";
import { FitAddon } from "./vendor/addon-fit.mjs";

const invoke = window.__TAURI__?.core?.invoke;
const listen = window.__TAURI__?.event?.listen;

async function loadConfig() {
  try {
    const r = await fetch("./config.json");
    if (r.ok) return await r.json();
  } catch (_) {}
  return {};
}

function applyBackground(cfg) {
  const bg = document.getElementById("bg");
  const b = cfg.background || {};
  if (b.image) bg.style.backgroundImage = `url("${b.image}")`;
  bg.style.opacity = b.opacity ?? 0.35;
  bg.style.filter = `blur(${b.blur ?? 0}px)`;
}

const setStatus = (s) => (document.getElementById("status").textContent = s);

async function main() {
  const cfg = await loadConfig();
  applyBackground(cfg);

  const t = cfg.terminal || {};
  const term = new Terminal({
    fontFamily: t.fontFamily || "JetBrains Mono, Consolas, monospace",
    fontSize: t.fontSize || 14,
    cursorBlink: true,
    allowTransparency: true,
    theme: { background: "rgba(0,0,0,0)" },
  });
  const fit = new FitAddon();
  term.loadAddon(fit);
  term.open(document.getElementById("terminal"));
  fit.fit();

  const sendResize = () => {
    fit.fit();
    if (invoke) invoke("ssh_resize", { cols: term.cols, rows: term.rows }).catch(() => {});
  };
  new ResizeObserver(sendResize).observe(document.getElementById("terminal"));

  if (!invoke || !listen) {
    term.writeln("Not running inside Tauri — SSH bridge unavailable (browser preview).");
    return;
  }

  // Remote shell output -> terminal (raw bytes).
  await listen("ssh-data", (e) => term.write(new Uint8Array(e.payload)));
  await listen("ssh-closed", () => {
    term.writeln("\r\n[disconnected]");
    setStatus("disconnected");
  });
  await listen("ssh-hostkey-changed", (e) => {
    term.writeln(`\r\n[WARNING] server host key changed: ${e.payload}`);
    setStatus("host key changed!");
  });

  // Host-key trust-on-first-use prompt.
  await listen("ssh-hostkey-prompt", (e) => {
    document.getElementById("fp").textContent = e.payload;
    document.getElementById("modal").classList.add("show");
  });
  const decide = (accept) => {
    document.getElementById("modal").classList.remove("show");
    invoke("ssh_hostkey_decision", { accept }).catch(() => {});
  };
  document.getElementById("hk-accept").onclick = () => decide(true);
  document.getElementById("hk-reject").onclick = () => decide(false);

  // Terminal input -> remote shell.
  term.onData((d) => invoke("ssh_send", { data: d }).catch(() => {}));

  document.getElementById("connect").onclick = async () => {
    setStatus("connecting…");
    try {
      await invoke("ssh_connect", {
        params: {
          host: document.getElementById("host").value,
          port: parseInt(document.getElementById("port").value, 10),
          user: document.getElementById("user").value,
          password: document.getElementById("pass").value || null,
        },
      });
      setStatus("connected");
      term.focus();
      sendResize();
    } catch (err) {
      setStatus("error");
      term.writeln(`\r\n[connect error] ${err}`);
    }
  };
}

main();
