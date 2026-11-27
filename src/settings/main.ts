import "@fontsource-variable/encode-sans/standard.css";
import "./settings.css";
import { mount } from "svelte";
import Settings from "./Settings.svelte";

const target = document.getElementById("app");
if (!target) throw new Error("Missing #app element");

export default mount(Settings, { target });
