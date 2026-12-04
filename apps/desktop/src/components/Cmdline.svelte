<!-- La linea de comandos de abajo. En NORMAL muestra mensajes; `:` escribe un comando e `i`
     escribe una pregunta propia para Claude (modo INSERT). Flechas: historial. -->
<script lang="ts">
  import { tick } from "svelte";
  import { ui, run } from "../lib/state.svelte";
  import { execute } from "../lib/commands";
  import { api } from "../lib/api";

  let value = $state("");
  let input: HTMLInputElement | undefined = $state();
  const history: string[] = [];
  let hpos = -1;

  const prefix = $derived(ui.mode === "COMMAND" ? ":" : ui.mode === "INSERT" ? "ask> " : "");

  $effect(() => {
    if (ui.mode !== "NORMAL") {
      value = "";
      hpos = -1;
      tick().then(() => input?.focus());
    }
  });

  async function submit() {
    const v = value.trim();
    const mode = ui.mode;
    ui.mode = "NORMAL";
    value = "";
    if (!v) return;
    history.unshift(`${mode}:${v}`);
    if (mode === "COMMAND") await execute(v);
    else await run(() => api.ask(v), "asked");
  }

  function key(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      submit();
    } else if (e.key === "Escape" || (e.key === "Backspace" && !value)) {
      e.preventDefault();
      ui.mode = "NORMAL";
    } else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      e.preventDefault();
      const same = history.filter((h) => h.startsWith(`${ui.mode}:`));
      hpos = Math.max(-1, Math.min(same.length - 1, hpos + (e.key === "ArrowUp" ? 1 : -1)));
      value = hpos < 0 ? "" : same[hpos].slice(ui.mode.length + 1);
    }
    e.stopPropagation();
  }
</script>

<div class="cmdline">
  {#if ui.mode === "NORMAL"}
    <span class="msg" class:err={ui.messageKind === "error"}>{ui.message}</span>
  {:else}
    <span class="prefix">{prefix}</span>
    <input bind:this={input} bind:value onkeydown={key} onblur={() => (ui.mode = "NORMAL")} spellcheck="false" aria-label={ui.mode === "COMMAND" ? "Command" : "Question for Claude"} />
  {/if}
</div>

<style>
  .cmdline {
    display: flex;
    height: 20px;
    line-height: 20px;
    padding: 0 4px;
    background: var(--normal-bg);
    white-space: nowrap;
    overflow: hidden;
  }
  .msg {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .prefix {
    color: var(--fg);
  }
  input {
    flex: 1;
    background: transparent;
    border: 0;
    padding: 0;
    line-height: 20px;
    caret-color: var(--fg);
  }
</style>
