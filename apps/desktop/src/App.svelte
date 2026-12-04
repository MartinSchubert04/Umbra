<!-- La ventana: barra de titulo (escuchar, settings), la respuesta de Claude, la
     transcripcion y abajo el campo para preguntar con el estado. Settings se abre encima. -->
<script lang="ts">
  import { onMount } from "svelte";
  import Titlebar from "./components/Titlebar.svelte";
  import AnswerCard from "./components/AnswerCard.svelte";
  import TranscriptCard from "./components/TranscriptCard.svelte";
  import Footer from "./components/Footer.svelte";
  import Settings from "./components/Settings.svelte";
  import ConfirmQuit from "./components/ConfirmQuit.svelte";
  import { init, ui } from "./lib/state.svelte";

  onMount(() => {
    init();
  });

  function key(e: KeyboardEvent) {
    if (e.key === "Escape" && ui.confirmQuit) {
      ui.confirmQuit = false;
      e.preventDefault();
    } else if (ui.confirmQuit) {
      // Con el cartel abierto no corren los atajos de la ventana.
    } else if (e.key === "Escape" && ui.settings_open) {
      ui.settings_open = false;
      e.preventDefault();
    } else if (e.key === "," && e.ctrlKey) {
      ui.settings_open = !ui.settings_open;
      e.preventDefault();
    }
  }
</script>

<svelte:window onkeydown={key} />

<main class="shell" class:through={ui.clickThrough}>
  {#if ui.ready}
    <Titlebar />
    <div class="content">
      <AnswerCard />
      <TranscriptCard />
    </div>
    <Footer />
    {#if ui.settings_open}<Settings />{/if}
    {#if ui.confirmQuit}<ConfirmQuit />{/if}
  {/if}
</main>

<style>
  .shell {
    position: relative;
    height: 100%;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    background: var(--bg);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius);
    overflow: hidden;
  }
  /* Con click-through no se puede tocar: el borde avisa que esta asi. */
  .shell.through {
    border-color: var(--warn);
  }
  .content {
    display: grid;
    grid-template-rows: minmax(0, 3fr) minmax(0, 2fr);
    gap: 8px;
    padding: 0 8px;
    min-height: 0;
  }
</style>
