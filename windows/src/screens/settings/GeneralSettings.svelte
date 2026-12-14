<script lang="ts">
  // Settings › General: the look, and keeping EditR in the tray.
  import { onMount } from "svelte";
  import { addFont, interfaceFonts, message, type InterfaceFont } from "../../lib/bridge";
  import { fontKeys, loadFont } from "../../lib/fonts";
  import { brain } from "../../lib/brain.svelte";
  import { look } from "../../lib/look.svelte";
  import { prefs, accentKey } from "../../lib/prefs.svelte";
  import { hex, styles, systemAccent, variables } from "../../lib/theme";
  import Button from "../../components/Button.svelte";
  import Segmented from "../../components/Segmented.svelte";
  import Switch from "../../components/Switch.svelte";
  import Labeled from "./Labeled.svelte";
  import Section from "./Section.svelte";

  const style = $derived(prefs.values.style);
  const key = $derived(fontKeys[style]);
  const chosen = $derived(prefs.values[key]);
  let fonts = $state<InterfaceFont[]>([]);
  let ready = $state(false);
  let adding = $state(false);
  let error = $state("");
  const sorted = $derived([...fonts].sort((a, b) => a.name.localeCompare(b.name)));

  onMount(async () => {
    try {
      fonts = await interfaceFonts();
      ready = true;
    } catch (e) {
      error = message(e);
    }
  });

  async function chooseFont(value: string | null) {
    const setting = key;
    adding = true;
    error = "";
    try {
      if (value === null) {
        const added = await addFont();
        if (!added) return;
        if (!fonts.some((f) => f.key === added.key)) fonts.push(added);
        value = added.key;
      }
      if (value) await loadFont(value);
      prefs.set(setting, value);
    } catch (e) {
      error = message(e);
    } finally {
      adding = false;
    }
  }

  const accent = $derived(prefs.values[accentKey(style)]);
  /** Each style's own colours and fonts, for its preview card. */
  const previews = $derived(
    styles.map((s) => {
      const v = variables({
        style: s.id,
        dark: look.dark,
        sansHeadings: prefs.values.folioSansHeadings,
        accentRGB: prefs.values[accentKey(s.id)],
        systemAccent: look.accent,
        mica: false,
      });
      const canvas = s.id === "native" ? v["surface-solid"] : v.canvas;
      return { ...s, v, canvas };
    }),
  );
  const accentLabel = $derived(style === "bloom" ? "Seed colour" : "Accent colour");

  function pick(event: Event) {
    const value = (event.currentTarget as HTMLInputElement).value;
    prefs.set(accentKey(style), parseInt(value.slice(1), 16));
  }
</script>

<Section header="Look" footer="System follows Windows' light or dark app mode. Daylight is always light and Midnight always dark.">
  <div class="previews">
    {#each previews as p (p.id)}
      <button
        type="button"
        class="preview"
        class:selected={p.id === style}
        title={p.summary}
        aria-label="{p.title} style"
        aria-pressed={p.id === style}
        style:background={p.canvas}
        style:border-radius={p.v["r-card"]}
        style:border-color={p.id === style ? "var(--primary)" : p.v.hairline}
        onclick={() => prefs.set("style", p.id)}
      >
        <span
          class="name"
          style:color={p.v.text}
          style:font-family={p.v["font-heading"]}
          style:font-weight={p.v["heading-weight"]}
          style:letter-spacing={p.v["heading-tracking"]}>{p.title}</span
        >
        <span
          class="eyebrow"
          style:color={p.v["text-2"]}
          style:font-family={p.v["eyebrow-font"]}
          style:letter-spacing={p.v["eyebrow-tracking"]}>Memories</span
        >
        <span class="swatches">
          <span class="capsule" style:width="34px" style:background={p.v.primary}></span>
          <span class="capsule" style:width="24px" style:background={p.v["secondary-container"]}></span>
          <span class="capsule" style:width="10px" style:background={p.v.tertiary}></span>
        </span>
      </button>
    {/each}
  </div>
  <div class="font-row">
    <label for="interface-font">Interface font</label>
    <select
      id="interface-font"
      class="field"
      disabled={adding}
      value={chosen}
      onchange={(e) => void chooseFont(e.currentTarget.value)}
    >
      <option value="">Style default</option>
      {#if chosen && !fonts.some((font) => font.key === chosen)}
        <option value={chosen} disabled>{ready ? "Font unavailable" : "Loading…"}</option>
      {/if}
      {#each sorted as font (font.key)}
        <option value={font.key}>{font.name}{font.key.startsWith("file:") ? " (EditR)" : ""}</option>
      {/each}
    </select>
    <Button disabled={adding} onclick={() => void chooseFont(null)}>Add Font…</Button>
  </div>
  {#if error}<span role="alert" class="error">{error}</span>{/if}
  {#if style === "folio" && !chosen}
    <Labeled title="Headings">
      <div class="narrow">
        <Segmented
          label="Headings"
          value={prefs.values.folioSansHeadings}
          options={[
            { value: false, label: "Serif" },
            { value: true, label: "Sans" },
          ]}
          onchange={(value) => prefs.set("folioSansHeadings", value)}
        />
      </div>
    </Labeled>
  {/if}
  <Labeled title="Appearance">
    <div class="narrow">
      <Segmented
        label="Appearance"
        value={prefs.values.appearance}
        options={[
          { value: "System", label: "System" },
          { value: "Daylight", label: "Daylight" },
          { value: "Midnight", label: "Midnight" },
        ]}
        onchange={(value) => prefs.set("appearance", value)}
      />
    </div>
  </Labeled>
  <Labeled title="Home">
    <Segmented
      label="Home layout"
      value={prefs.values.homeTiles}
      options={[{ value: false, label: "List" }, { value: true, label: "Tiles" }]}
      onchange={(value) => prefs.set("homeTiles", value)}
    />
  </Labeled>
  {#if style === "native" || style === "bloom"}
    <div>
      <Labeled title={accentLabel}>
        {#if accent !== systemAccent}
          <Button
            title="Follow the accent colour chosen in Windows' Settings › Personalization › Colors"
            onclick={() => prefs.set(accentKey(style), systemAccent)}>Use System Colour</Button
          >
        {/if}
        <input
          class="colour"
          type="color"
          aria-label={accentLabel}
          value={hex(accent === systemAccent ? look.accent : accent)}
          onchange={pick}
        />
      </Labeled>
    </div>
  {/if}
</Section>

<Section header="Tray">
  <Switch
    title="Keep EditR in the tray"
    detail="Review AI changes, jot down a thought or search from the tray. Closing the window keeps EditR running there."
    checked={brain.config?.enable_menu_bar_utility ?? false}
    onchange={(value) => void brain.setting("enable_menu_bar_utility", String(value))}
  />
</Section>

<style>
  .font-row {
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
  }
  .font-row label {
    margin-right: auto;
  }
  .font-row select {
    width: min(280px, 100%);
    min-width: 0;
  }
  .previews {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 12px;
  }
  @media (max-width: 800px) {
    .previews {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  .preview {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    padding: 12px;
    border: 1px solid;
    text-align: left;
  }
  .preview.selected {
    border-width: 2px;
    padding: 11px;
  }
  .name {
    font-size: 17px;
  }
  .eyebrow {
    font-size: 11px;
  }
  .swatches {
    display: flex;
    gap: 6px;
  }
  .capsule {
    height: 10px;
    border-radius: 999px;
  }
  .narrow {
    width: min(280px, 100%);
  }
  .colour {
    width: 44px;
    height: 32px;
    padding: 2px;
    border: 1px solid var(--control-stroke);
    border-radius: var(--r-control);
    background: var(--surface-high);
  }
</style>
