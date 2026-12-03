// The main window loads App; the tray panel loads the same page with ?panel and gets Panel.
import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import Panel from "./Panel.svelte";

const target = document.getElementById("app")!;
export default new URLSearchParams(location.search).has("panel") ? mount(Panel, { target }) : mount(App, { target });
