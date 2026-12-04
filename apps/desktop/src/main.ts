import { mount } from "svelte";
import "@fontsource-variable/jetbrains-mono";
import "./styles/theme.css";
import "./styles/base.css";
import App from "./App.svelte";

// Sin menu contextual del navegador fuera de los campos de texto.
window.addEventListener("contextmenu", (e) => {
  if (!(e.target as HTMLElement).closest("input, textarea")) e.preventDefault();
});

export default mount(App, { target: document.getElementById("app")! });
