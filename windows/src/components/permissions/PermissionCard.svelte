<script lang="ts">
  // One permission request, drawn like a Windows notification: who is asking and for what, the
  // exact command, an optional plain-words explanation, and the answers, as the Mac's
  // PermissionCard.
  import { permissions, type PermissionRequest } from "../../lib/permissions.svelte";
  import Button from "../Button.svelte";
  import Icon from "../Icon.svelte";
  import Avatar from "../chat/Avatar.svelte";

  let {
    request,
    compact = false,
    setAside = false,
  }: {
    request: PermissionRequest;
    compact?: boolean;
    /** Shown from a badge, where Dismiss hands the request back to the app. */
    setAside?: boolean;
  } = $props();

  let note = $state("");
  let noting = $state(false);
  let expanded = $state(false);
  let denyMenu = $state(false);
  let now = $state(Date.now());
  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });
  const name = $derived(request.name);
  const left = $derived(Math.max(0, Math.round(request.left - (now - permissions.read) / 1000)));
  const share = $derived(Math.min(1, left / Math.max(1, request.total)));
  const long = $derived(request.detail.length > 120 || request.detail.split("\n").length > 3);

  function deny() {
    permissions.answer(request.id, false, note);
  }
  function dismiss() {
    if (setAside) permissions.answer(request.id, null);
    else permissions.dismiss(request.id);
  }
  function key(event: KeyboardEvent) {
    // Enter allows, as the Mac's default button, on the window's own cards only.
    if (!compact && event.key === "Enter" && !noting && (event.target as HTMLElement).tagName !== "BUTTON") {
      event.preventDefault();
      permissions.answer(request.id, true);
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section class="request" class:compact aria-label="{name} asks to {request.title}" onkeydown={key}>
  <header>
    <Avatar {name} size={compact ? 28 : 34} />
    <div class="ask">
      <div class="who"><span class="t-headline">{name}</span> <span class="secondary">asks to</span></div>
      <div class="title t-callout">{request.title}</div>
    </div>
    <span class="timer" class:low={left < 10} title="{left} seconds left. After that, {name} asks you itself.">
      <svg viewBox="0 0 36 36" aria-hidden="true">
        <circle cx="18" cy="18" r="15" class="ring" />
        <circle cx="18" cy="18" r="15" class="arc" stroke-dasharray="{share * 94.25} 94.25" />
      </svg>
      <span class="count">{left}</span>
    </span>
  </header>

  {#if request.detail}
    <div class="command">
      <pre class="field mono selectable"><span class="text" class:clamped={!expanded} style:--lines={compact ? 2 : 3}>{request.detail}</span></pre>
      {#if long}
        <button type="button" class="link t-caption" onclick={() => (expanded = !expanded)}>{expanded ? "Show Less" : "Show All"}</button>
      {/if}
    </div>
  {/if}
  {#if request.cwd}
    <div class="cwd t-caption secondary" title={request.cwd}><Icon name="folder" size={14} /><span>{request.cwd}</span></div>
  {/if}

  {#if request.explaining}
    <div class="explaining t-callout secondary"><span class="spinner"></span> Explaining in plain words…</div>
  {:else if request.explanation}
    <div class="card accented explanation">
      <div class="said t-callout"><Icon name="sparkles" size={16} /><span class="selectable">{request.explanation}</span></div>
      <span class="t-caption2">Written by an AI. Check the exact command before you decide.</span>
    </div>
  {/if}

  {#if noting}
    <form
      class="note"
      onsubmit={(e) => {
        e.preventDefault();
        deny();
      }}
    >
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" placeholder="Tell {name} why (optional)" aria-label="Why you're denying this" autofocus bind:value={note} />
      <Button type="submit">Deny</Button>
    </form>
  {/if}

  <div class="actions">
    {#if !request.explanation && !request.explaining}
      <Button
        kind="plain"
        icon="sparkles"
        title="Explain this request in plain words, using the explainer chosen in Settings › Connected AIs"
        onclick={() => permissions.explain(request.id)}>Explain</Button
      >
    {/if}
    <span class="spacer"></span>
    <Button
      kind="plain"
      title={setAside
        ? `Hand this back to ${name}, which asks you itself`
        : `Put this aside. It waits as a red badge beside ${name} in chats and Set Up AIs until ${name} stops waiting.`}
      onclick={dismiss}>Dismiss</Button
    >
    <span class="split" title="Refuse. {name} is told you declined. Use the arrow to add a note.">
      <Button onclick={deny}>Deny</Button>
      <button type="button" class="arrow" aria-label="More ways to deny" aria-expanded={denyMenu} onclick={() => (denyMenu = !denyMenu)}
        ><Icon name="chevronDown" size={12} /></button
      >
      {#if denyMenu}
        <div class="menu" role="menu">
          <button
            type="button"
            role="menuitem"
            onclick={() => {
              denyMenu = false;
              noting = true;
            }}>Deny with a Note…</button
          >
        </div>
      {/if}
    </span>
    <Button kind="primary" title="Let {name} do this once" onclick={() => permissions.answer(request.id, true)}>Allow</Button>
  </div>
</section>

<style>
  .request {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 16px;
    background: var(--surface-solid);
    border: 1px solid var(--hairline);
    border-radius: var(--r-container);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.14);
    animation: arrive 0.25s cubic-bezier(0.2, 0.8, 0.3, 1);
  }
  :global([data-style="folio"]) .request,
  :global([data-style="bloom"]) .request {
    background: var(--surface-high);
    box-shadow: none;
  }
  .request.compact {
    padding: 12px;
    box-shadow: none;
  }
  header {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .ask {
    flex: 1;
    min-width: 0;
  }
  .title {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .timer {
    position: relative;
    flex: none;
    width: 30px;
    height: 30px;
    color: var(--primary);
  }
  .timer.low {
    color: #f7630c;
  }
  .timer svg {
    width: 30px;
    height: 30px;
    rotate: -90deg;
  }
  .ring,
  .arc {
    fill: none;
    stroke-width: 3.5;
  }
  .ring {
    stroke: var(--secondary-container);
  }
  .arc {
    stroke: currentColor;
    stroke-linecap: round;
    transition: stroke-dasharray 1s linear;
  }
  .count {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    font-size: 10px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .command {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
  }
  pre {
    margin: 0;
    min-height: 0;
    padding: 8px 10px;
    font-size: 13px;
    white-space: pre-wrap;
    word-break: break-word;
  }
  /* Whole lines only: a line clamp would show part of the next line in the padding. */
  pre {
    line-height: 1.45;
  }
  .text {
    display: block;
  }
  .clamped {
    max-height: calc(var(--lines) * 1.45em);
    overflow: hidden;
  }
  .link {
    padding: 0;
    border: none;
    background: none;
    color: var(--primary);
  }
  .cwd {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .cwd span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    direction: rtl;
    text-align: left;
  }
  .explaining {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .explanation {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px;
  }
  .said {
    display: flex;
    gap: 8px;
  }
  .said :global(svg) {
    flex: none;
    margin-top: 2px;
  }
  .note {
    display: flex;
    gap: 8px;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .split {
    position: relative;
    display: inline-flex;
  }
  .split :global(.button) {
    border-top-right-radius: 0;
    border-bottom-right-radius: 0;
  }
  .arrow {
    display: inline-flex;
    align-items: center;
    padding: 0 6px;
    border: 1px solid var(--control-stroke);
    border-left: none;
    border-radius: 0 var(--r-control) var(--r-control) 0;
    background: var(--surface-high);
  }
  .arrow:hover {
    background: var(--secondary-container);
  }
  .menu {
    position: absolute;
    bottom: calc(100% + 4px);
    right: 0;
    z-index: 40;
    min-width: 180px;
    padding: 4px;
    background: var(--surface-solid);
    border: 1px solid var(--hairline);
    border-radius: var(--r-card);
    box-shadow: 0 8px 16px rgba(0, 0, 0, 0.14);
  }
  .menu button {
    width: 100%;
    min-height: 32px;
    padding: 0 10px;
    border: none;
    background: none;
    border-radius: var(--r-control);
    text-align: left;
  }
  .menu button:hover {
    background: var(--secondary-container);
  }
  .spinner {
    width: 14px;
    height: 14px;
    border-radius: 999px;
    border: 2px solid var(--secondary-container);
    border-top-color: var(--primary);
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @keyframes arrive {
    from {
      opacity: 0;
      transform: translateY(-8px);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .request {
      animation: none;
    }
  }
</style>
