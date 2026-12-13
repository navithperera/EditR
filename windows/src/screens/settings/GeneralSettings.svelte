<script lang="ts">
  // Settings › General: the look, and keeping EditR in the tray.
  import { brain } from "../../lib/brain.svelte";
  import { look } from "../../lib/look.svelte";
  import { prefs } from "../../lib/prefs.svelte";
  import { hex, styles, systemAccent, variables, type Style } from "../../lib/theme";
  import Button from "../../components/Button.svelte";
  import Segmented from "../../components/Segmented.svelte";
  import Switch from "../../components/Switch.svelte";
  import Labeled from "./Labeled.svelte";
  import Section from "./Section.svelte";

  const style = $derived(prefs.values.style);
  const accent = $derived(prefs.values.accentRGB);
  /** Each style's own colours and fonts, for its preview card. */
  const previews = $derived(
    styles.map((s) => {
      const v = variables({
        style: s.id,
        dark: look.dark,
        sansHeadings: prefs.values.folioSansHeadings,
        accentRGB: accent,
        systemAccent: look.accent,
        mica: false,
      });
      const canvas = s.id === "native" ? v["surface-solid"] : v.canvas;
      return { ...s, v, canvas };
    }),
  );
  const accentLabel = $derived(style === "folio" ? "Accent colour (Folio uses terracotta)" : style === "bloom" ? "Seed colour" : "Accent colour");

  function pick(event: Event) {
    const value = (event.currentTarget as HTMLInputElement).value;
    prefs.set("accentRGB", parseInt(value.slice(1), 16));
  }
</script>

<Section header="Look" footer="System follows Windows' light or dark app mode. Daylight is always light and Midnight always dark.">
  <Segmented
    label="Style"
    value={style}
    options={styles.map((s) => ({ value: s.id, label: s.title }))}
    onchange={(value: Style) => prefs.set("style", value)}
  />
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
  {#if style === "folio"}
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
  {#if style !== "retro"}
    <div class:disabled={style === "folio"}>
      <Labeled title={accentLabel}>
        {#if accent !== systemAccent}
          <Button
            disabled={style === "folio"}
            title="Follow the accent colour chosen in Windows' Settings › Personalization › Colors"
            onclick={() => prefs.set("accentRGB", systemAccent)}>Use My PC's</Button
          >
        {/if}
        <input
          class="colour"
          type="color"
          aria-label={accentLabel}
          disabled={style === "folio"}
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
  .disabled {
    opacity: 0.5;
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
