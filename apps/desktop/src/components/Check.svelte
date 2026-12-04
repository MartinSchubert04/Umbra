<!-- Checkbox o radio estilo Neovim: [x] / (•). Todo el renglon es clickeable y el borde del
     foco tiene contraste 3:1 (el relleno queda con el tono normal). -->
<script lang="ts">
  let {
    checked,
    label,
    hint = "",
    radio = false,
    disabled = false,
    onchange,
  }: { checked: boolean; label: string; hint?: string; radio?: boolean; disabled?: boolean; onchange: (v: boolean) => void } = $props();
</script>

<label class="check" class:disabled>
  <input type={radio ? "radio" : "checkbox"} {checked} {disabled} onchange={(e) => onchange(e.currentTarget.checked)} />
  <span class="box" aria-hidden="true">{radio ? (checked ? "(•)" : "( )") : checked ? "[x]" : "[ ]"}</span>
  <span class="label">{label}{#if hint}<span class="comment"> {hint}</span>{/if}</span>
</label>

<style>
  .check {
    display: flex;
    align-items: flex-start;
    gap: 1ch;
    cursor: pointer;
    padding: 0 2px;
  }
  @media (hover: hover) and (pointer: fine) {
    .check:hover {
      background: var(--cursorline);
    }
  }
  .check.disabled {
    cursor: default;
    color: var(--comment);
  }
  input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .box {
    flex: none;
    color: var(--identifier);
    block-size: 1lh;
  }
  .check:has(input:focus-visible) {
    outline: 1px solid var(--identifier);
  }
  .label {
    min-width: 0;
  }
</style>
