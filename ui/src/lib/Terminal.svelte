<script>
  import { onMount, onDestroy } from "svelte";
  import { Terminal } from "@xterm/xterm";
  import { FitAddon } from "@xterm/addon-fit";
  import { api, listen } from "./ipc.js";
  import { registerTerminal, xtermTheme, currentTheme } from "./appearance.js";
  import { registerTerm } from "./terminals.js";
  import { routeInput } from "./state.js";

  export let sessionId;
  export let active = true;

  let el, term, fit, ro, unregTheme, unregTerm;
  let unlistenData, unlistenClosed;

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
    unregTerm = registerTerm(sessionId, term);
    doFit();

    ro = new ResizeObserver(doFit);
    ro.observe(el);
    term.onData((d) => sessionId && routeInput(sessionId, d));

    // Ctrl+Shift+C copies the selection, Ctrl+Shift+V pastes. Returning false
    // keeps the keys from reaching the shell (plain Ctrl+C stays SIGINT).
    term.attachCustomKeyEventHandler((e) => {
      if (e.type !== "keydown" || !e.ctrlKey || !e.shiftKey) return true;
      const k = e.key.toLowerCase();
      if (k === "c") {
        const sel = term.getSelection();
        if (sel) navigator.clipboard.writeText(sel).catch(() => {});
        return false;
      }
      if (k === "v") {
        navigator.clipboard
          .readText()
          .then((t) => t && sessionId && routeInput(sessionId, t))
          .catch(() => {});
        return false;
      }
      return true;
    });

    unlistenData = await listen("ssh-data", (e) => {
      if (e.payload.session_id === sessionId) term.write(new Uint8Array(e.payload.bytes));
    });
    unlistenClosed = await listen("ssh-closed", (e) => {
      if (e.payload === sessionId) term.writeln("\r\n[disconnected]");
    });
  });

  onDestroy(() => {
    ro?.disconnect();
    unregTheme?.();
    unregTerm?.();
    unlistenData?.();
    unlistenClosed?.();
    term?.dispose();
  });
</script>

<div class="term" bind:this={el}></div>

<style>
  .term { height: 100%; width: 100%; }
  .term :global(.xterm) { height: 100%; }
</style>
