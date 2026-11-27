import "@fontsource-variable/encode-sans/standard.css";
import { mount } from "svelte";
import Wheel from "./Wheel.svelte";

const target = document.getElementById("app");
if (!target) throw new Error("Missing #app element");

export default mount(Wheel, { target });
