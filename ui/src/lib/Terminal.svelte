<script>
  import { onMount, onDestroy } from "svelte";
  import { Terminal } from "@xterm/xterm";
  import { FitAddon } from "@xterm/addon-fit";
  import { api } from "./ipc.js";
  import { registerTerminal, xtermTheme, currentTheme } from "./appearance.js";
  import { registerTerm } from "./terminals.js";
  import { routeInput } from "./state.js";

  export let sessionId;
  export let active = true;

  let el, term, fit, ro, unregTheme, unregTerm;

  function restyle(t) {
    if (!term || !t) return;
    term.options.theme = xtermTheme(t.terminal);
    term.options.fontFamily = t.terminal.font_family;
    term.options.fontSize = t.terminal.font_size;
    queueMicrotask(doFit);
  }

  function doFit() {
    if (!fit || !term) return;
    try { fit.fit(); } catch (_) {}
    if (sessionId) api.sshResize(sessionId, term.cols, term.rows).catch(() => {});
  }

  // Re-fit when this pane becomes visible (xterm mis-sizes while display:none).
  $: if (active && term) queueMicrotask(() => { doFit(); term.focus(); });

  onMount(async () => {
    term = new Terminal({
      fontFamily: "JetBrains Mono, Consolas, monospace",
      fontSize: 14,
      cursorBlink: true,
      allowTransparency: true,
      theme: { background: "rgba(0,0,0,0)" },
    });
    fit = new FitAddon();
    term.loadAddon(fit);
    term.open(el);
    restyle(currentTheme());
    unregTheme = registerTerminal(restyle);
    doFit();

    ro = new ResizeObserver(doFit);
    ro.observe(el);
    term.onData((d) => sessionId && routeInput(sessionId, d));

    // Register (and flush any output buffered before mount) only after onData is
    // attached, so xterm's reply to the ConPTY cursor query in that buffer is
    // routed back to the shell instead of being dropped.
    unregTerm = registerTerm(sessionId, term);

    // Ctrl+V (or Ctrl+Shift+V) pastes, Ctrl+Shift+C copies. Plain Ctrl+C stays
    // SIGINT. Paste is handled exactly once here: preventDefault stops the
    // browser's native paste event (xterm would otherwise paste again), and
    // returning false stops xterm sending ^V - which PSReadLine/ConPTY treats as
    // its own paste, the cause of the local CMD/PowerShell double paste.
    term.attachCustomKeyEventHandler((e) => {
      if (e.type !== "keydown" || !e.ctrlKey) return true;
      const k = e.key.toLowerCase();
      if (k === "v") {
        e.preventDefault();
        navigator.clipboard
          .readText()
          .then((t) => t && sessionId && routeInput(sessionId, t))
          .catch(() => {});
        return false;
      }
      if (k === "c" && e.shiftKey) {
        const sel = term.getSelection();
        if (sel) navigator.clipboard.writeText(sel).catch(() => {});
        return false;
      }
      return true;
    });
  });

  onDestroy(() => {
    ro?.disconnect();
    unregTheme?.();
    unregTerm?.();
    term?.dispose();
  });
</script>

<div class="term" bind:this={el}></div>

<style>
  .term { height: 100%; width: 100%; }
  .term :global(.xterm) { height: 100%; }
</style>
