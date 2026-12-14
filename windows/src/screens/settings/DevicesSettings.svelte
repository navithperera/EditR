<script lang="ts">
  import { phoneAccess } from "../../lib/computer";
  // Settings › Devices: pair Android phones and other computers, and choose what each one may do.
  // A port of PhoneSettings in macos/EditR/Views/Phones.swift and OtherMacsSection in OtherMac.swift.
  import { ask } from "@tauri-apps/plugin-dialog";
  import { brain } from "../../lib/brain.svelte";
  import { companion, message, openOtherComputer, type DeviceRow, type LinkedComputer } from "../../lib/bridge";
  import { devices } from "../../lib/devices.svelte";
  import { ago } from "../../lib/format";
  import Button from "../../components/Button.svelte";
  import Icon from "../../components/Icon.svelte";
  import Switch from "../../components/Switch.svelte";
  import ConnectSheet from "../../sheets/ConnectSheet.svelte";
  import PairingSheet from "../../sheets/PairingSheet.svelte";
  import Labeled from "./Labeled.svelte";
  import Section from "./Section.svelte";

  let pairing = $state(false);
  let connecting = $state(false);

  $effect(() => {
    void devices.follow();
  });
  // Away from home: look up this PC's addresses every ten seconds while the pane is open.
  $effect(() => {
    void companion.refresh();
    const timer = setInterval(() => void companion.refresh(), 10_000);
    return () => clearInterval(timer);
  });

  const s = $derived(devices.status);
  const status = $derived.by(() => {
    if (!s?.enabled) return "Off. Phones can't reach this PC.";
    if (!s.listening) return "Starting…";
    const online = s.devices.filter((d) => d.connected).length;
    return online === 0 ? "On. No phone is connected right now." : `On. ${online} phone${online === 1 ? " is" : "s are"} connected.`;
  });
  const tailscale = $derived(s?.network.remote.filter((r) => r.tailscale) ?? []);
  const vpn = $derived(s?.network.remote[0]);

  const levels = [
    { value: "normal", label: "Normal memories" },
    { value: "personal", label: "Normal and personal" },
    { value: "private", label: "Everything, including private" },
  ];

  function footer(d: DeviceRow) {
    if (d.kind === "mac")
      return `${d.name} can see and copy this PC's memories up to this level. It can't change anything here. To let it replace its memories with this PC's, choose Everything, including private.`;
    const parts = [
      d.changes === "read"
        ? "Memories added or edited on this phone are refused."
        : d.changes === "full"
          ? "Memories added or edited on this phone are saved at once, without review. Each change still shows in History."
          : "Memories added or edited on this phone wait in the Review Queue for you.",
    ];
    if (d.requests === "answer") parts.push("Allow and Deny from the phone need its fingerprint or face.");
    return parts.join(" ");
  }

  async function pair() {
    await devices.run(() => companion.pair());
    pairing = true;
  }

  async function remove(d: DeviceRow) {
    const computer = d.kind === "mac";
    const sure = await ask(
      computer
        ? "It can't connect again until you pair it anew."
        : "It can't connect again until you pair it anew, and it deletes the memories it kept for offline reading.",
      { title: `Remove ${d.name}?`, kind: "warning", okLabel: computer ? "Remove Computer" : "Remove Phone", cancelLabel: "Cancel" },
    );
    if (sure) await devices.run(() => companion.remove(d.id));
  }

  async function forget(link: LinkedComputer) {
    const sure = await ask("To see its memories again, connect to it anew. Remove this PC on the other computer too, in Settings › Devices.", {
      title: `Forget ${link.name}?`,
      kind: "warning",
      okLabel: "Forget Computer",
      cancelLabel: "Cancel",
    });
    if (sure) await devices.run(() => companion.linkForget(link.id));
  }

  function open(link: LinkedComputer) {
    void openOtherComputer(link.id, link.name).catch((error) => (brain.error = message(error)));
  }

  const linkedOn = (iso: string) => new Date(iso).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
</script>

<Section
  footer="Install EditR on your Android phone, or open EditR on another computer, then pair it here. Phones connect to this PC directly over your network, with keys only your PC and phone know, and only while EditR is open. Turn on Keep EditR in the tray in General to keep your phone connected after closing the window.{'\n\n'}The first time phones can connect, Windows asks whether EditR may use your network. Choose Allow for private networks."
>
  <Switch title="Let paired phones connect" detail={status} checked={!!s?.enabled} onchange={(on) => void devices.run(() => companion.enable(on))} />
  {#if s?.issue}
    <p class="warn row t-callout"><Icon name="warning" size={16} />{s.issue}</p>
  {/if}
  {#if s?.enabled && s.network.public}
    <p class="warn row t-callout">
      <Icon name="warning" size={16} />
      Windows treats “{s.network.public}” as a public network, so its firewall keeps phones out. To let them in, open Windows Settings › Network & internet, choose this network and set it to Private network.
    </p>
  {/if}
  {#if devices.error}
    <p class="warn row t-callout selectable"><Icon name="warning" size={16} />{devices.error}</p>
  {/if}
  <div>
    <Button icon="qr" onclick={pair}>Pair a Phone or Computer…</Button>
  </div>
</Section>

<Section
  header="Away from home"
  footer="Paired phones learn this PC's addresses each time they connect, so once they've connected at home with Tailscale on, they find it anywhere. You can also type an address on the phone in Settings › Your Computer. Your PC must be awake with EditR open."
>
  {#if tailscale.length}
    <div class="away">
      <span class="good"><Icon name="globe" /></span>
      <span class="stack tight">
        <span>Phones can reach this PC from anywhere through Tailscale</span>
        <span class="t-caption secondary selectable">{[s?.network.tailscale, tailscale[0].address].filter(Boolean).join(" · ")}</span>
      </span>
    </div>
  {:else if vpn}
    <div class="away">
      <span class="vpn"><Icon name="vpn" /></span>
      <span class="stack tight">
        <span>A VPN is on: phones on the same VPN can reach this PC</span>
        <span class="t-caption secondary selectable">{vpn.address}</span>
      </span>
    </div>
  {:else}
    <div class="away">
      <span class="secondary"><Icon name="wifi" /></span>
      <span class="stack tight">
        <span>Phones connect on the same Wi-Fi</span>
        <span class="t-caption secondary">To connect from anywhere, install Tailscale on this PC and your phone and sign in to both.</span>
      </span>
    </div>
  {/if}
</Section>

<Section
  header="Other computers"
  footer="See another computer's memories here as they are there, and bring some or all of them over. Nothing is copied to this PC until you choose Add or Replace. On the other computer, choose Pair a Phone or Mac (Pair a Phone or Computer on a PC) to get a code."
>
  {#each s?.links.links ?? [] as link (link.id)}
    <div class="linked">
      <span class="dot" role="img" aria-label={link.online ? "Connected" : "Not connected"} class:online={link.online}></span>
      <span class="secondary"><Icon name="laptop" /></span>
      <span class="stack tight grow">
        <span>{link.name}</span>
        <span class="t-caption secondary">Linked {linkedOn(link.paired)}</span>
      </span>
      <Button icon="openWindow" onclick={() => open(link)}>Open</Button>
      <Button kind="subtle" icon="trash" label="Forget {link.name}" title="Forget {link.name}" onclick={() => forget(link)} />
    </div>
  {/each}
  <div>
    <Button icon="laptop" onclick={() => (connecting = true)}>Connect to Another Computer…</Button>
  </div>
</Section>

{#each s?.devices ?? [] as d (d.id)}
  <Section footer={footer(d)}>
    {#snippet heading()}
      <span class="dot" role="img" aria-label={d.connected ? "Connected" : "Not connected"} class:online={d.connected}></span>
      <span class="secondary"><Icon name={d.kind === "mac" ? "laptop" : "phone"} size={16} /></span>
      <span class="t-headline">{d.name}</span>
      {#if d.model && d.model !== d.name}<span class="secondary">{d.model}</span>{/if}
      <span class="grow"></span>
      <span class="secondary t-callout">{d.connected ? "Connected" : d.lastSeen ? `Last seen ${ago(d.lastSeen)}` : "Not connected yet"}</span>
    {/snippet}
    {#if d.kind !== "mac"}
      <Labeled title="Memory changes">
        <select class="field" aria-label="Memory changes from {d.name}" value={d.changes} onchange={(e) => void devices.run(() => companion.device(d.id, e.currentTarget.value, null))}>
          <option value="read">Read only</option>
          <option value="suggest">Suggest, for my review</option>
          <option value="full">Full access, no review</option>
        </select>
      </Labeled>
    {/if}
    <Labeled title="Can see">
      <select class="field" aria-label="What {d.name} can see" value={d.level} onchange={(e) => void devices.run(() => companion.level(d.id, e.currentTarget.value))}>
        {#each levels as l (l.value)}<option value={l.value}>{l.label}</option>{/each}
      </select>
    </Labeled>
    {#if d.kind !== "mac"}
      <Switch
        title="Approve and reject changes from this phone"
        checked={d.approve}
        onchange={(on) => void devices.run(() => companion.device(d.id, null, on))}
      />
      <Labeled title="Chats">
        <select class="field" aria-label="Chats on {d.name}" value={d.chat} onchange={(e) => void devices.run(() => companion.modes(d.id, e.currentTarget.value, null))}>
          <option value="off">Off</option>
          <option value="read">Read</option>
          <option value="post">Read and post</option>
        </select>
      </Labeled>
      <Labeled title="Computer Use">
        <select class="field" aria-label="Computer Use on {d.name}" value={phoneAccess(d.computer, d.chat)}
          onchange={(e) => void devices.run(() => companion.computer(d.id, e.currentTarget.value))}>
          <option value="off">Off</option>
          <option value="watch">Follow and stop</option>
          <option value="control" disabled={d.chat !== "post"}>Control</option>
        </select>
      </Labeled>
      <p class="secondary">Control requires Read and post. This phone can see approval screenshots and answer requests. A new instruction stops the current turn for review.</p>
      <Labeled title="AI permission requests">
        <select
          class="field"
          aria-label="AI permission requests on {d.name}"
          value={d.requests}
          onchange={(e) => void devices.run(() => companion.modes(d.id, null, e.currentTarget.value))}
        >
          <option value="off">Off</option>
          <option value="see">See them</option>
          <option value="answer">See and answer</option>
        </select>
      </Labeled>
    {/if}
    <div class="end">
      <span class="danger-button"><Button icon="trash" onclick={() => remove(d)}>{d.kind === "mac" ? "Remove Computer…" : "Remove Phone…"}</Button></span>
    </div>
  </Section>
{/each}

{#if pairing}
  <PairingSheet
    onclose={() => {
      pairing = false;
      void companion.pairEnd();
    }}
  />
{/if}
{#if connecting}
  <ConnectSheet onclose={() => (connecting = false)} />
{/if}

<style>
  select {
    width: 260px;
  }
  .warn {
    margin: 0;
    gap: 8px;
    align-items: flex-start;
    color: var(--caution);
  }
  .away,
  .linked {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .tight {
    gap: 2px;
    min-width: 0;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .good {
    display: inline-flex;
    color: #2ea043;
  }
  .vpn {
    display: inline-flex;
    color: var(--primary);
  }
  .secondary {
    display: inline-flex;
  }
  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--text) 30%, transparent);
  }
  .dot.online {
    background: #2ea043;
  }
  .end {
    display: flex;
    justify-content: flex-end;
  }
  .danger-button :global(.button) {
    color: var(--danger);
  }
</style>
