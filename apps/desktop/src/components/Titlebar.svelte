<!-- Barra de titulo (la ventana no tiene marco): nombre, el boton de escuchar con el nivel
     del audio, y settings / click-through / esconder. Se arrastra desde cualquier hueco. -->
<script lang="ts">
  import { EyeOff, Minus, MousePointerClick, Settings, X } from "@lucide/svelte";
  import { api } from "../lib/api";
  import { run, toggleListen, ui } from "../lib/state.svelte";

  // Nivel en 0..5 barras (escala logaritmica: la voz anda entre -45 y -10 dB).
  const bars = $derived.by(() => {
    const db = 20 * Math.log10(Math.max(ui.level.them, 1e-5));
    return Math.max(0, Math.min(5, Math.round((db + 50) / 8)));
  });
  // "connected", "reconnecting…", un error: lo que no sea "listening" mientras escucha.
  const problem = $derived(ui.status.listening && ui.status.them && ui.status.them !== "listening" ? ui.status.them : "");
</script>

<header class="bar" data-tauri-drag-region>
  <span class="logo" data-tauri-drag-region aria-hidden="true"></span>
  <span class="name" data-tauri-drag-region>Umbra</span>
  {#if ui.settings?.hide_from_capture}
    <span class="stealth" title="Hidden from screen sharing and recordings" data-tauri-drag-region><EyeOff size={13} /></span>
  {/if}
  <span class="grow" data-tauri-drag-region></span>

  <button
    class="btn sm listen"
    class:on={ui.status.listening}
    onclick={toggleListen}
    title={`${ui.status.listening ? "Stop" : "Start"} listening (Ctrl+Shift+L)`}
  >
    {#if ui.status.listening}
      <span class="dot" aria-hidden="true"></span>
      <span class="meter" aria-hidden="true">
        {#each [1, 2, 3, 4, 5] as i (i)}<span class="b" class:lit={i <= bars} style="--h: {i * 20}%"></span>{/each}
      </span>
      Stop
    {:else}
      <span class="dot idle" aria-hidden="true"></span>
      Listen
    {/if}
  </button>
  {#if problem}<span class="problem ellipsis" title={problem}>{problem}</span>{/if}

  <span class="tools">
    <button class="icon-btn" class:on={ui.settings_open} onclick={() => (ui.settings_open = !ui.settings_open)} title="Settings (Ctrl+,)" aria-label="Settings">
      <Settings size={15} />
    </button>
    <button class="icon-btn" class:on={ui.clickThrough} onclick={() => run(() => api.clickThrough(!ui.clickThrough))} title="Click-through: clicks go to the window behind (Ctrl+Shift+X)" aria-label="Click-through">
      <MousePointerClick size={15} />
    </button>
    <button class="icon-btn" onclick={() => run(() => api.hide())} title="Hide (Ctrl+Shift+Space). Umbra keeps listening." aria-label="Hide">
      <Minus size={15} />
    </button>
    <button class="icon-btn close" onclick={() => (ui.confirmQuit = true)} title="Quit Umbra" aria-label="Quit Umbra">
      <X size={15} />
    </button>
  </span>
</header>

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 42px;
    padding: 0 6px 0 12px;
  }
  /* Eclipse: un disco con una sombra que lo tapa casi entero, como el icono. */
  .logo {
    width: 14px;
    height: 14px;
    flex: none;
    border-radius: 50%;
    background: var(--text);
    box-shadow: inset 4px -2px 0 1px var(--bg-solid, #0c0c0c);
  }
  .name {
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .stealth {
    display: grid;
    color: var(--text-3);
  }
  .listen {
    gap: 6px;
    min-width: 84px;
  }
  .listen.on {
    color: var(--danger);
    border-color: color-mix(in srgb, var(--danger) 45%, transparent);
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--danger);
    animation: pulse 1.6s ease-in-out infinite;
  }
  .dot.idle {
    background: var(--text-3);
    animation: none;
  }
  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }
  .meter {
    display: inline-flex;
    align-items: flex-end;
    gap: 1.5px;
    height: 12px;
  }
  .b {
    width: 2.5px;
    height: var(--h);
    border-radius: 1px;
    background: var(--line-strong);
    transition: background 0.08s;
  }
  .b.lit {
    background: var(--danger);
  }
  .problem {
    max-width: 120px;
    font-size: 11.5px;
    color: var(--warn);
  }
  .tools {
    display: flex;
    gap: 2px;
  }
  /* La cruz se pone roja al pasar por encima: avisa que cierra, no esconde. */
  @media (hover: hover) and (pointer: fine) {
    .close:hover {
      color: var(--accent-ink);
      background: var(--danger);
    }
  }
</style>
