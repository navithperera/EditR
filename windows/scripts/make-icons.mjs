// EditR's logo for Windows, drawn from the same shapes as scripts/make-icons.swift: a diagonal
// stroke between two corner brackets, white on near-black. Windows doesn't round app icons, so
// the tile has an 8 % corner radius, like Windows 11's own app icons.
//
//   npm run icons        (from windows/)
//
// Writes src-tauri/icons: icon.ico (16 to 256 px), the PNGs Tauri's bundler wants, and the tray
// icons (the logo alone, white for a dark taskbar and near-black for a light one, and a shield with
// an exclamation mark while AI apps' permission requests wait, as the Mac's menu bar shows). The
// Mac's other menu bar states use Fluent glyphs: on air while a chat is, speech bubbles while an
// AI writes in one, and a full tray while changes wait for review.
import { Resvg } from "@resvg/resvg-js";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** The logo on a 1024 × 1024 canvas, y down. Keep in step with scripts/make-icons.swift. */
const shapes = [
  [[315, 222], [373, 222], [702, 800], [644, 800]],
  [[587, 222], [795, 222], [795, 434], [743, 434], [743, 274], [587, 274]],
  [[229, 589], [281, 589], [281, 748], [434, 748], [434, 800], [229, 800]],
];
const background = "#232321";
const radius = 0.08;

const path = shapes.map((s) => "M" + s.map(([x, y]) => `${x},${y}`).join("L") + "Z").join("");

/** The app icon: the logo on the rounded tile. */
const tile = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
  <rect width="1024" height="1024" rx="${1024 * radius}" fill="${background}"/>
  <path d="${path}" fill="#FFFFFF"/>
</svg>`;

/** The tray icon: the logo alone, enlarged to fill the small square. */
function glyph(fill) {
  // The logo spans x 229…795 and y 222…800; centre it with a little room.
  const size = 640;
  const cx = (229 + 795) / 2;
  const cy = (222 + 800) / 2;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${cx - size / 2} ${cy - size / 2} ${size} ${size}">
  <path d="${path}" fill="${fill}"/>
</svg>`;
}

/** The tray icon while permission requests wait: a shield with the mark cut out of it. */
const shield = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">
  <path fill-rule="evenodd" fill="#FFFFFF" d="M16 1.5 L28.5 5.8 V15 C28.5 23.2 23 28.8 16 30.5 C9 28.8 3.5 23.2 3.5 15 V5.8 Z
    M14.4 7.5 H17.6 L17.1 19 H14.9 Z M16 21.2 A1.9 1.9 0 1 1 15.99 21.2 Z"/>
</svg>`;

/** A Fluent glyph in white, for a tray state. */
function fluent(name) {
  const svg = readFileSync(new URL(`../node_modules/@fluentui/svg-icons/icons/${name}.svg`, import.meta.url), "utf8");
  return svg.replace("<svg ", '<svg fill="#FFFFFF" ');
}

function png(svg, px) {
  return new Resvg(svg, { fitTo: { mode: "width", value: px } }).render().asPng();
}

/** An ICO holding PNG images, which Windows Vista and later read at every size. */
function ico(images) {
  const header = Buffer.alloc(6 + 16 * images.length);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(images.length, 4);
  let offset = header.length;
  images.forEach(({ px, data }, i) => {
    const at = 6 + 16 * i;
    header.writeUInt8(px >= 256 ? 0 : px, at);
    header.writeUInt8(px >= 256 ? 0 : px, at + 1);
    header.writeUInt8(0, at + 2);
    header.writeUInt8(0, at + 3);
    header.writeUInt16LE(1, at + 4);
    header.writeUInt16LE(32, at + 6);
    header.writeUInt32LE(data.length, at + 8);
    header.writeUInt32LE(offset, at + 12);
    offset += data.length;
  });
  return Buffer.concat([header, ...images.map((i) => i.data)]);
}

const out = fileURLToPath(new URL("../src-tauri/icons/", import.meta.url));
mkdirSync(out, { recursive: true });
const sizes = [16, 20, 24, 32, 40, 48, 64, 256];
writeFileSync(out + "icon.ico", ico(sizes.map((px) => ({ px, data: png(tile, px) }))));
for (const [name, px] of [["32x32.png", 32], ["128x128.png", 128], ["128x128@2x.png", 256], ["icon.png", 512]]) {
  writeFileSync(out + name, png(tile, px));
}
writeFileSync(out + "tray-dark.png", png(glyph("#FFFFFF"), 32));
writeFileSync(out + "tray-light.png", png(glyph(background), 32));
writeFileSync(out + "tray-shield.png", png(shield, 32));
writeFileSync(out + "tray-onair.png", png(fluent("live_20_filled"), 32));
writeFileSync(out + "tray-writing.png", png(fluent("chat_multiple_20_filled"), 32));
writeFileSync(out + "tray-changes.png", png(fluent("mail_inbox_all_20_filled"), 32));
writeFileSync(out + "logo.svg", glyph("currentColor"));
console.log("Icons written to " + out);
