<script lang="ts">
  import { app } from "../lib/app.svelte";
  import Modal from "./Modal.svelte";

  const groups: { title: string; keys: [string[], string][] }[] = [
    {
      title: "Everywhere",
      keys: [
        [["Ctrl", "K"], "Search commands and decks"],
        [["Ctrl", "S"], "Sync"],
        [["Tab"], "Next section, ⇧ goes back"],
        [["g", "h"], "Overview"],
        [["g", "d"], "Decks"],
        [["g", "s"], "Statistics"],
        [["g", "k"], "Kanji"],
        [["g", ","], "Settings"],
        [["/"], "Browse cards"],
        [["a"], "New card"],
        [["?"], "This help"],
      ],
    },
    {
      title: "Studying",
      keys: [
        [["␣"], "Show answer, then “Good”"],
        [["1", "2", "3", "4"], "Again, Hard, Good, Easy"],
        [["u"], "Undo the last rating"],
        [["r"], "Replay audio"],
        [["e"], "Edit note"],
        [["-"], "Bury card until tomorrow"],
        [["="], "Bury note until tomorrow"],
        [["@"], "Suspend card"],
        [["Ctrl", "1–4"], "Set flag"],
        [["Esc"], "Stop studying"],
        [["1", "␣"], "Free practice: Again, Knew it"],
      ],
    },
    {
      title: "Lists",
      keys: [
        [["j", "k"], "Down, up"],
        [["↵"], "Open or study"],
        [["f"], "Free practice, not rated"],
        [["m"], "More new cards today"],
        [["h", "l"], "Collapse and expand deck"],
        [["o"], "Deck settings, new cards per day"],
        [["v"], "Reverse cards for the deck"],
        [["n"], "New deck"],
        [["r"], "Rename"],
        [["x"], "Export deck"],
        [["i"], "Import"],
        [["Del"], "Delete"],
      ],
    },
    {
      title: "Cards and editor",
      keys: [
        [["↵"], "Cards: open deck"],
        [["⌫"], "Cards: one level back"],
        [["/"], "Search the open deck; at the top, all"],
        [["␣"], "Preview: flip question and answer"],
        [["e"], "Edit note"],
        [["s"], "Suspend and unsuspend"],
        [["↵"], "New card: into the first field"],
        [["Ctrl", "↵"], "Save note"],
        [["Ctrl", "⇧", "C"], "Cloze from selection"],
        [["Tab"], "Next field (in a text field)"],
        [["Ctrl", "Tab"], "Switch section, even in a text field"],
      ],
    },
  ];
</script>

<Modal onclose={() => (app.overlay = null)} width={860}>
  <div class="body scroll">
    <h2 class="view-title">Keyboard</h2>
    <div class="cols">
      {#each groups as g (g.title)}
        <section>
          <h3 class="label">{g.title}</h3>
          <div class="rows">
            {#each g.keys as [keys, text] (text)}
              <div class="row">
                <span>{text}</span>
                <span class="k">{#each keys as key (key)}<kbd>{key}</kbd>{/each}</span>
              </div>
            {/each}
          </div>
        </section>
      {/each}
    </div>
  </div>
</Modal>

<style>
  .body {
    padding: 30px 32px 32px;
  }
  .view-title {
    font-size: 34px;
    margin-bottom: 22px;
  }
  .cols {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 26px 36px;
  }
  .label {
    margin-bottom: 8px;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 8px 0;
    font-size: 13px;
    color: var(--muted);
  }
  .k {
    display: flex;
    gap: 4px;
    flex: none;
  }
  @media (max-width: 760px) {
    .cols {
      grid-template-columns: 1fr;
    }
  }
</style>
