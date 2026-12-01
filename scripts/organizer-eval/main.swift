// Runs the app's MemoryOrganizerService on fixture exports in a disposable vault.
// Usage: organizer-eval <engine> <direct|approval> <vault-root> <export.md>...
import Foundation

let args = CommandLine.arguments
let helper = URL(fileURLWithPath: args[1])
let mode = args[2]
let root = args[3]
setenv("EDITR_SUPPORT_DIR", root + "/Support", 1)
struct Vault: Decodable, Sendable { let id: String }
var engine = EditrEngineClient(executable: helper)
engine.vaultID = try await engine.run(
  ["vault", "init", "--path", root + "/Brain", "--name", "Evaluation"], as: Vault.self
).id
try await engine.execute(["config", "set", "--key", "write_mode", "--value", mode])
for file in args.dropFirst(4) {
  let raw = try String(contentsOfFile: file, encoding: .utf8)
  let start = Date()
  let outcome = try await MemoryOrganizerService(engine: engine).organize(raw, source: nil) { _ in }
  let seconds = String(format: "%.1f s", Date().timeIntervalSince(start))
  if case .organized(let summary) = outcome {
    print("  \((file as NSString).lastPathComponent): \(summary.text) (\(seconds))")
  } else {
    print("  Apple Intelligence is unavailable on this Mac.")
    exit(2)
  }
  if mode == "approval" {
    struct Proposal: Decodable, Sendable { let proposal_id, target_path: String }
    for p in try await engine.run(["proposals", "list"], as: [Proposal].self) {
      do { try await engine.execute(["proposals", "approve", "--id", p.proposal_id]) } catch {
        print("  APPROVE FAILED \(p.target_path): \(error.localizedDescription)")
      }
    }
  }
}
