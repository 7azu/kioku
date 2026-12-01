import "./app.css";

import { mount } from "svelte";

import App from "./App.svelte";
import type { Settings, WalTheme } from "./lib/api";
import { app, setTheme } from "./lib/app.svelte";

// The window hands over the settings and the pywal colours before the page
// runs, so the very first frame is already painted in the right colours.
const boot = window as { __KIOKU_THEME__?: WalTheme | null; __KIOKU_SETTINGS__?: Settings };
if (boot.__KIOKU_SETTINGS__) app.settings = boot.__KIOKU_SETTINGS__;
setTheme(boot.__KIOKU_THEME__ ?? null);

export default mount(App, { target: document.getElementById("app")! });
