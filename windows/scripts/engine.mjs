// Copy the release engine where Tauri bundles it: src-tauri/binaries/editr-engine-<target>.exe.
// Build it first with `cargo build --release -p editr-engine` in rust/.
//
//   npm run engine        (from windows/)
import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";

const source = fileURLToPath(new URL("../../rust/target/release/editr-engine.exe", import.meta.url));
const folder = fileURLToPath(new URL("../src-tauri/binaries/", import.meta.url));
if (!existsSync(source)) {
  console.error(`No engine at ${source}. Run: cd rust; cargo build --release -p editr-engine`);
  process.exit(1);
}
mkdirSync(folder, { recursive: true });
copyFileSync(source, folder + "editr-engine-x86_64-pc-windows-msvc.exe");
console.log("Engine copied to " + folder);
