<!-- El overlay: respuesta arriba, transcripcion abajo, statusline y linea de comandos.
     Teclas tipo Neovim cuando la ventana tiene el foco (ver Help.svelte). -->
<script lang="ts">
  import { onMount } from "svelte";
  import AnswerPane from "./components/AnswerPane.svelte";
  import TranscriptPane from "./components/TranscriptPane.svelte";
  import Statusline from "./components/Statusline.svelte";
  import Cmdline from "./components/Cmdline.svelte";
  import Settings from "./components/Settings.svelte";
  import Help from "./components/Help.svelte";
  import { api } from "./lib/api";
  import { init, run, ui } from "./lib/state.svelte";

  let answerEl: HTMLDivElement | undefined = $state();
  let transcriptEl: HTMLDivElement | undefined = $state();
  let pendingG = false;

  onMount(() => {
    init();
  });

  function key(e: KeyboardEvent) {
    if (ui.mode !== "NORMAL" || e.ctrlKey || e.altKey || e.metaKey) return;
    const t = e.target as HTMLElement;
    if (t.closest("input, textarea")) return;
    if (ui.float) {
      if (e.key === "q") ui.float = null;
      return;
    }
    const g = pendingG;
    pendingG = false;
    switch (e.key) {
      case ":":
        ui.mode = "COMMAND";
        break;
      case "i":
        ui.mode = "INSERT";
        break;
      case "a":
        run(() => api.ask(), "asked");
        break;
      case "j":
        answerEl?.scrollBy({ top: 40 });
        break;
      case "k":
        answerEl?.scrollBy({ top: -40 });
        break;
      case "J":
        transcriptEl?.scrollBy({ top: 40 });
        break;
      case "K":
        transcriptEl?.scrollBy({ top: -40 });
        break;
      case "g":
        if (g) answerEl?.scrollTo({ top: 0 });
        else pendingG = true;
        break;
      case "G":
        answerEl?.scrollTo({ top: answerEl.scrollHeight });
        break;
      case "s":
        ui.float = "settings";
        break;
      case "?":
        ui.float = "help";
        break;
      case "q":
        run(() => api.hide());
        break;
      default:
        return;
    }
    e.preventDefault();
  }
</script>

<svelte:window onkeydown={key} />

<main class="shell" class:through={ui.clickThrough}>
  {#if ui.ready}
    <AnswerPane bind:el={answerEl} />
    <div class="split" aria-hidden="true"></div>
    <TranscriptPane bind:el={transcriptEl} />
    <Statusline />
    <Cmdline />
    {#if ui.float === "settings"}<Settings />{:else if ui.float === "help"}<Help />{/if}
  {/if}
</main>

<style>
  .shell {
    position: relative;
    height: 100%;
    display: grid;
    grid-template-rows: minmax(0, 3fr) 1px minmax(0, 2fr) 20px 20px;
    background: var(--normal-bg);
    border: 1px solid var(--separator);
    overflow: hidden;
  }
  /* Con click-through no se puede tocar: se marca el borde para saber que esta asi. */
  .shell.through {
    border-color: var(--todo);
  }
  .split {
    background: var(--separator);
  }
</style>
