// The main window loads App; the tray panel loads the same page with ?panel and gets Panel, and
// another computer's window ?other=<id> and gets OtherWindow.
import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import AIPointer from "./AIPointer.svelte";
import DirectBubble from "./DirectBubble.svelte";
import OtherWindow from "./OtherWindow.svelte";
import Panel from "./Panel.svelte";
import { followSliders } from "./lib/sliders";

followSliders();
const target = document.getElementById("app")!;
const query = new URLSearchParams(location.search);
const other = query.get("other");
export default other ? mount(OtherWindow, { target, props: { id: other } }) : query.has("pointer") ? mount(AIPointer, { target }) : query.has("direct") ? mount(DirectBubble, { target }) : query.has("panel") ? mount(Panel, { target }) : mount(App, { target });
