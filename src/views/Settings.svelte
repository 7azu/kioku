<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  import Segmented from "../components/Segmented.svelte";
  import { api } from "../lib/api";
  import {
    app,
    attempt,
    checkUpdate,
    installUpdate,
    loadSyncInfo,
    saveSettings,
    syncNow,
    toast,
  } from "../lib/app.svelte";
  import { fmtBytes, fmtDate } from "../lib/format";
  import { lift } from "../lib/lift";
  import { ACCENTS, type Accent, builtinPalette } from "../lib/theme";

  let info = $state<{ dataDir: string; version: string; ankiVersion: string; walPath: string } | null>(null);
  let cardColors = $state<"theme" | "deck">(app.settings.cardColors ?? "theme");
  let colors = $state<"auto" | "dark" | "light">(app.settings.colors ?? "auto");
  let frame = $state<"auto" | "on" | "off">(app.settings.frame ?? "auto");
  let updateCheck = $state<"on" | "off">(app.settings.updateCheck === false ? "off" : "on");

  $effect(() => {
    if (cardColors !== (app.settings.cardColors ?? "theme")) void saveSettings({ cardColors });
  });
  $effect(() => {
    if (colors !== (app.settings.colors ?? "auto")) void saveSettings({ colors });
  });
  $effect(() => {
    if (updateCheck !== (app.settings.updateCheck === false ? "off" : "on"))
      void saveSettings({ updateCheck: updateCheck === "on" });
  });
  $effect(() => {
    if (frame === (app.settings.frame ?? "auto")) return;
    void saveSettings({ frame });
    void invoke("set_frame", { frame }).catch(() => {});
  });

  /** The colours come from pywal; otherwise they are the built-in ones, which take an accent. */
  const fromWallpaper = $derived(colors === "auto" && app.wallpaperColors);
  const accents = $derived(
    ([null, ...Object.keys(ACCENTS)] as (Accent | null)[]).map((name) => ({
      name,
      color: builtinPalette(app.palette.dark, name).accent,
    })),
  );

  onMount(async () => {
    info = await invoke<typeof info>("app_info").catch(() => null);
    await loadSyncInfo();
  });

  // sync login; the password is only sent once and never stored
  let server = $state("");
  let username = $state("");
  let password = $state("");
  let loggingIn = $state(false);
  const canLogin = $derived(server.trim() !== "" && username.trim() !== "" && password !== "" && !loggingIn);

  async function login() {
    if (!canLogin) return;
    loggingIn = true;
    const result = await attempt(() => api.syncLogin(server, username, password));
    loggingIn = false;
    if (!result) return;
    password = "";
    app.sync.info = result;
    toast("Signed in");
    await syncNow(true);
  }

  async function logout() {
    await attempt(() => api.syncLogout());
    await loadSyncInfo();
  }

  function since(secs: number | null): string {
    if (!secs) return "never";
    const mins = Math.round((Date.now() / 1000 - secs) / 60);
    if (mins < 1) return "just now";
    if (mins < 60) return `${mins} min ago`;
    const hours = Math.round(mins / 60);
    if (hours < 24) return `${hours} h ago`;
    return new Date(secs * 1000).toLocaleDateString("en-GB", { day: "numeric", month: "long" });
  }

  // re-render the relative time now and then
  let tick = $state(0);
  onMount(() => {
    const timer = setInterval(() => tick++, 30_000);
    return () => clearInterval(timer);
  });
  const lastSync = $derived.by(() => {
    void tick;
    return since(app.sync.info?.lastSync ?? null);
  });

  const updateStatus = $derived.by(() => {
    void tick;
    const u = app.update;
    if (u.checking) return "Looking on GitHub …";
    if (u.found) return `A newer version is out: ${u.found.version}.`;
    if (u.checkedAt) return `Up to date · checked ${since(Math.floor(u.checkedAt / 1000))}.`;
    return "New versions come from the releases on GitHub.";
  });

  /** What the running installation is doing, in words. */
  const installStep = $derived.by(() => {
    const p = app.update.progress;
    if (!p) return "";
    switch (p.stage) {
      case "download":
        return p.total ? `Downloading ${fmtBytes(p.downloaded)} of ${fmtBytes(p.total)}` : `Downloading ${fmtBytes(p.downloaded)}`;
      case "sync":
        return "Syncing your progress first …";
      case "install":
        return "Installing …";
      case "restart":
        return "Starting the new version …";
    }
  });
  /** Share of the download done, 0 to 1; the later steps fill the bar. */
  const installShare = $derived.by(() => {
    const p = app.update.progress;
    if (!p) return 0;
    if (p.stage !== "download") return 1;
    return p.total ? Math.min(1, p.downloaded / p.total) : 0;
  });
</script>

<div class="view">
  <div class="view-head">
    <div>
      <span class="label">{info ? `kioku ${info.version}` : "kioku"}</span>
      <h1 class="view-title">Settings</h1>
    </div>
  </div>

  <div class="cols scroll roomy stage">
    <article use:lift class="card lift">
      <div class="card-head"><span class="title">Appearance</span></div>
      <div class="rows">
        <div class="row">
          <div>
            <p class="strong">Card colours</p>
            <p class="muted small">“App” shows cards in your colours. “Deck” leaves background and text as the deck defines them.</p>
          </div>
          <Segmented bind:value={cardColors} options={[{ value: "theme", label: "App" }, { value: "deck", label: "Deck" }]} />
        </div>
        <div class="row">
          <div>
            <p class="strong">Colour scheme</p>
            <p class="muted small">
              {#if app.wallpaperColors}
                “Auto” takes the colours pywal makes from your wallpaper and changes with it.
              {:else}
                “Auto” follows the light or dark mode of your system.
              {/if}
            </p>
          </div>
          <Segmented
            bind:value={colors}
            options={[{ value: "auto", label: "Auto" }, { value: "dark", label: "Dark" }, { value: "light", label: "Light" }]}
          />
        </div>
        {#if fromWallpaper}
          <div class="row">
            <div>
              <p class="strong">Wallpaper colours</p>
              <p class="muted small">Background, surface, text and accent as they are now.</p>
            </div>
            <div class="swatches">
              <i style:background="var(--bg)" title="Background"></i>
              <i style:background="var(--surface-3)" title="Surface"></i>
              <i style:background="var(--fg)" title="Text"></i>
              <i style:background="var(--accent)" title="Accent"></i>
            </div>
          </div>
        {:else}
          <div class="row">
            <div>
              <p class="strong">Accent</p>
              <p class="muted small">A colour for what stands out, or none.</p>
            </div>
            <div class="accents">
              {#each accents as a (a.name)}
                <button
                  class:on={(app.settings.accent ?? null) === a.name}
                  style:background={a.color}
                  title={a.name ?? "none"}
                  aria-label={`Accent: ${a.name ?? "none"}`}
                  onclick={() => saveSettings({ accent: a.name })}
                ></button>
              {/each}
            </div>
          </div>
        {/if}
        <div class="row">
          <div>
            <p class="strong">Window frame</p>
            <p class="muted small">
              The title bar and borders of your desktop. “Auto” leaves them out on tiling window managers.
            </p>
          </div>
          <Segmented
            bind:value={frame}
            options={[{ value: "auto", label: "Auto" }, { value: "on", label: "On" }, { value: "off", label: "Off" }]}
          />
        </div>
      </div>
    </article>

    <article use:lift class="card lift">
      <div class="card-head"><span class="title">Data</span></div>
      <div class="rows">
        <div class="row">
          <div>
            <p class="strong">Collection</p>
            <p class="muted small path">{info?.dataDir ?? "…"}</p>
            <p class="muted small">Once a day, on start, a backup goes into “backups”; the last 14 are kept.</p>
          </div>
        </div>
        <div class="row">
          <div>
            <p class="strong">Get cards</p>
            <p class="muted small">Decks from an .apkg file, or a whole Anki profile.</p>
          </div>
          <button class="pill" onclick={() => (app.overlay = { kind: "import" })}>Import</button>
        </div>
        <div class="row">
          <div>
            <p class="strong">Deck settings</p>
            <p class="muted small">Daily limits, FSRS and learning steps are set per deck: in “Decks” with <kbd>o</kbd>.</p>
          </div>
        </div>
      </div>
    </article>

    <article use:lift class="card lift">
      <div class="card-head"><span class="title">Sync</span></div>
      <div class="rows">
        {#if app.sync.info?.endpoint}
          <div class="row">
            <div>
              <p class="strong">{app.sync.info.username} on {app.sync.info.endpoint.replace(/^https?:\/\//, "").replace(/\/$/, "")}</p>
              <p class="muted small">
                Last synced {lastSync}{app.sync.media ? " · media transferring …" : ""}. Automatically on start and on
                quit, otherwise with <kbd>Ctrl</kbd> <kbd>S</kbd>.
              </p>
            </div>
            <button class="pill" disabled={app.sync.busy} onclick={() => syncNow()}>
              {app.sync.busy ? "Running …" : "Now"}
            </button>
          </div>
          <div class="row">
            <div>
              <p class="strong">Sign out</p>
              <p class="muted small">The collection here stays; it just is no longer synced.</p>
            </div>
            <button class="pill ghost" onclick={logout}>Sign out</button>
          </div>
        {:else}
          <div class="row">
            <div>
              <p class="strong">Your own sync server</p>
              <p class="muted small">
                Keeps progress, cards and media in step with your other computers. The server runs on your PC
                (kioku-sync-server), on the road through Tailscale.
              </p>
            </div>
          </div>
          <form
            class="login"
            onsubmit={(e) => {
              e.preventDefault();
              void login();
            }}
          >
            <input class="field" placeholder="Server, e.g. pc or 100.x.y.z" bind:value={server} spellcheck="false" />
            <div class="pair">
              <input class="field" placeholder="User" bind:value={username} spellcheck="false" autocomplete="username" />
              <input
                class="field"
                type="password"
                placeholder="Password"
                bind:value={password}
                autocomplete="current-password"
              />
            </div>
            <button class="pill primary" type="submit" disabled={!canLogin}>
              {loggingIn ? "Connecting …" : "Sign in"}
            </button>
          </form>
        {/if}
      </div>
    </article>

    <article use:lift class="card lift">
      <div class="card-head"><span class="title">Updates</span></div>
      <div class="rows">
        <div class="row">
          <div>
            <p class="strong">{info ? `kioku ${info.version}` : "kioku"}</p>
            <p class="muted small">{updateStatus}</p>
          </div>
          <button
            class="pill"
            disabled={app.update.checking || app.update.progress !== null}
            onclick={() => checkUpdate()}
          >
            {app.update.checking ? "Checking …" : "Check for updates"}
          </button>
        </div>
        {#if app.update.found}
          {@const found = app.update.found}
          <div class="row">
            <div class="grow">
              <p class="strong">kioku {found.version}</p>
              <p class="muted small">
                {found.date ? `Released ${fmtDate(new Date(found.date * 1000))}. ` : ""}Installs over this version and
                starts kioku again; your cards stay where they are.
              </p>
              {#if found.notes}<p class="muted small notes">{found.notes}</p>{/if}
              {#if found.manual}<p class="muted small">{found.manual}</p>{/if}
              {#if app.update.progress}
                <div class="progress" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(installShare * 100)}>
                  <i style:width={`${installShare * 100}%`}></i>
                </div>
                <p class="muted small">{installStep}</p>
              {/if}
            </div>
            <button
              class="pill primary"
              disabled={found.manual !== null || app.update.progress !== null}
              onclick={installUpdate}
            >
              {app.update.progress ? "Installing …" : "Install"}
            </button>
          </div>
        {/if}
        {#if app.update.error}
          <p class="error small" role="alert">{app.update.error}</p>
        {/if}
        <div class="row">
          <div>
            <p class="strong">Check on start</p>
            <p class="muted small">Looks once when kioku starts and tells you about a new version. Installing always waits for you.</p>
          </div>
          <Segmented bind:value={updateCheck} options={[{ value: "on", label: "On" }, { value: "off", label: "Off" }]} />
        </div>
      </div>
    </article>

    <article use:lift class="card lift outline">
      <div class="card-head"><span class="title">About</span></div>
      <div class="rows">
        <div class="row">
          <div>
            <p class="strong">Study core</p>
            <p class="muted small">
              Scheduling, card format and import come from Anki's Rust core{info ? ` (${info.ankiVersion})` : ""}, AGPL-3.0.
              The interface is its own.
            </p>
          </div>
        </div>
        <div class="row">
          <div>
            <p class="strong">Keyboard</p>
            <p class="muted small">All shortcuts at a glance with <kbd>?</kbd>, commands with <kbd>Ctrl</kbd> <kbd>K</kbd>.</p>
          </div>
          <button class="pill ghost" onclick={() => (app.overlay = { kind: "help" })}>Show</button>
        </div>
      </div>
    </article>
  </div>
</div>

<style>
  .cols {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(340px, 1fr));
    grid-auto-rows: max-content;
    gap: var(--gap);
    align-content: start;
  }
  .card {
    gap: 6px;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    padding: 16px 0;
  }
  .strong {
    font-weight: 550;
  }
  .small {
    font-size: 12.5px;
    margin-top: 3px;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .notes {
    white-space: pre-line;
    display: -webkit-box;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .progress {
    height: 4px;
    margin: 12px 0 2px;
    border-radius: var(--r-pill);
    background: var(--surface-3);
    overflow: hidden;
  }
  .progress i {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
    transition: width 0.1s linear;
  }
  .error {
    color: var(--again);
    padding: 0 0 14px;
    user-select: text;
  }
  .path {
    font-family: var(--mono);
    font-size: 11.5px;
    user-select: text;
    overflow-wrap: anywhere;
  }
  .login {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 4px 0 16px;
  }
  .login .pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .login .pill {
    align-self: flex-end;
  }
  .swatches {
    display: flex;
    flex: none;
  }
  .accents {
    display: flex;
    flex: none;
    gap: 8px;
  }
  .accents button {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1px var(--line);
    transition: box-shadow 0.15s var(--ease);
  }
  .accents button.on {
    box-shadow:
      0 0 0 2px var(--surface),
      0 0 0 3.5px var(--fg);
  }
  .swatches i {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    margin-left: -7px;
    box-shadow: 0 0 0 2px var(--surface), inset 0 0 0 1px var(--line);
  }
</style>
