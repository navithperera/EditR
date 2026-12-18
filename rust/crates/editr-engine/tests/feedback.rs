//! Fixes for problems an agent reported while using EditR over MCP. Each test opens a small
//! fixture vault from `tests/fixtures/` that reproduces one problem.
mod common;
use common::*;
use serde_json::json;
use std::collections::BTreeSet;

/// Item 1: an imported project keeps its role, work, outcome, people and dates, and every
/// statement records which AI, conversation and excerpt it came from.
#[test]
fn imports_keep_project_details_and_provenance() {
    let v = Vault::open("captain", "direct");
    let excerpt = "I was team captain for Team 7 in the Northwind case competition. We built a \
        logistics pricing model with Iris and Theo and placed third out of 32 teams.";
    let result = call(
        "reconcile",
        json!({"source_ai": "ChatGPT", "conversation": "Case competition prep", "facts": [
            {"category": "project", "topic": "Case competition", "field": "role",
             "claim": "Team captain of Team 7.", "excerpt": excerpt},
            {"category": "project", "topic": "Case competition", "field": "work",
             "claim": "Built a logistics pricing model.", "excerpt": excerpt},
            {"category": "project", "topic": "Case competition", "field": "outcome",
             "claim": "Placed third out of 32 teams.", "excerpt": excerpt},
            {"category": "project", "topic": "Case competition", "field": "people",
             "claim": "Iris and Theo.", "excerpt": excerpt},
            {"category": "project", "topic": "Case competition", "field": "ended",
             "claim": "The final was in March 2026."},
            {"category": "project", "topic": "Case competition",
             "claim": "Was team captain in a case competition.", "excerpt": excerpt},
        ]}),
    );
    assert_eq!(result["new"], 5, "{result}");
    assert_eq!(result["duplicate"], 1, "{result}");
    let note = v.read("projects/case-competition.md");
    assert!(note.contains("ended: 2026-03"), "{note}");
    let overview = note.split("## Overview").nth(1).expect("Overview section");
    for line in [
        "- Role: Team captain of Team 7. _(chatgpt)_",
        "- Work: Built a logistics pricing model. _(chatgpt)_",
        "- Outcome: Placed third out of 32 teams. _(chatgpt)_",
        "- People: Iris and Theo. _(chatgpt)_",
    ] {
        assert!(overview.contains(line), "{line} missing from {note}");
    }
    // The evidence lives in a sidecar an agent can ask for, not in the note.
    assert!(!note.contains("Northwind"));
    let records = call(
        "provenance",
        json!({"path": "projects/case-competition.md"}),
    );
    let records = records["records"].as_array().unwrap();
    let role = records
        .iter()
        .find(|r| r["statement"] == "Role: Team captain of Team 7.")
        .expect("role record");
    assert_eq!(role["source"], "chatgpt");
    assert_eq!(role["conversation"], "Case competition prep");
    assert!(
        role["excerpt"]
            .as_str()
            .unwrap()
            .starts_with("I was team captain")
    );
    assert_eq!(role["captured"], editr_core::storage::today());
    // The repeated statement gains ChatGPT's evidence alongside its original "imported" tag.
    assert!(records.iter().any(
        |r| r["statement"] == "Was team captain in a case competition." && r["source"] == "chatgpt"
    ));
    assert!(v.root.join("_provenance/case-competition.jsonl").is_file());
    // Provenance for an excluded note stays private.
    v.write(".editrignore", "projects/\n");
    call("sync", json!({}));
    fails(
        "provenance",
        json!({"path": "projects/case-competition.md"}),
    );
}

/// Item 2: a bullet joining two unrelated facts is split, and each fact is filed separately.
#[test]
fn combined_statements_are_split_before_filing() {
    let v = Vault::open("combined", "direct");
    let result = reconcile(
        "chatgpt",
        json!([
            {"category": "project", "topic": "Tide-gauge data viewer", "field": "work",
             "related": ["macOS telemetry tools"],
             "claim": "Explored building macOS telemetry utilities and an Tide-gauge data viewer tool"},
            {"category": "profile", "section": "interests", "topic": "Profile",
             "claim": "Plays the piano and speaks fluent Japanese."},
            {"category": "project", "topic": "EditR",
             "claim": "EditR syncs memories from ChatGPT, Gemini and Claude."},
        ]),
    );
    assert_eq!(result["facts"], 5, "{result}");
    let gauge = v.read("projects/tide-gauge-viewer.md");
    assert!(gauge.contains("- Explored building an Tide-gauge data viewer tool."));
    assert!(
        !gauge.contains("telemetry"),
        "split pieces drop the other's links: {gauge}"
    );
    assert!(
        !gauge.contains("Work:"),
        "a split statement loses its single field label"
    );
    let telemetry = v.read("projects/macos-telemetry-utilities.md");
    assert!(
        telemetry.contains("- Explored building macOS telemetry utilities."),
        "{telemetry}"
    );
    let core = v.read("profile/core.md");
    assert!(core.contains("- Plays the piano.") && core.contains("- Speaks fluent Japanese."));
    assert!(
        v.read("projects/editr.md")
            .contains("ChatGPT, Gemini and Claude")
    );
}

/// Item 3: the same fact in other words is caught in its note and across the vault, and notes
/// that share a fact are linked through Related.
#[test]
fn near_duplicates_are_caught_and_linked() {
    let v = Vault::open("duplicates", "direct");
    let result = reconcile(
        "gemini",
        json!([
            {"category": "profile", "section": "education", "topic": "Profile",
             "claim": "Accepted Master's offer from the University of Northgate for Marine Biology."},
            {"category": "profile", "section": "education", "topic": "Profile",
             "claim": "Scored 92 in the final exam."},
            {"category": "project", "topic": "Northgate scholarship",
             "claim": "Accepted the Northgate MSc offer in Marine Biology."},
        ]),
    );
    assert_eq!(result["duplicate"], 1, "{result}");
    assert_eq!(result["new"], 2, "{result}");
    let core = v.read("profile/core.md");
    assert_eq!(core.matches("Northgate").count(), 1, "{core}");
    assert!(
        core.contains("Scored 92"),
        "a different number is a new fact"
    );
    // The duplicate still counts as Gemini's evidence for the existing statement.
    let records = call("provenance", json!({"path": "profile/core.md"}));
    assert!(
        records["records"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["source"] == "gemini"
                && r["statement"].as_str().unwrap().contains("Northgate"))
    );
    let scholarship = v.read("projects/northgate-scholarship.md");
    assert!(
        scholarship.contains("## Related\n\n- [[projects/msc-applications|MSc applications]]"),
        "{scholarship}"
    );
    let near: Vec<_> = result["near_duplicates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["existing_path"].as_str().unwrap())
        .collect();
    assert_eq!(near, ["profile/core.md", "projects/msc-applications.md"]);
}

/// Item 4: status follows the content. An import that says a project finished completes it,
/// and the audit flags notes whose status contradicts what they say.
#[test]
fn status_follows_completion_language() {
    let v = Vault::open("finished", "direct");
    let audit = call("audit", json!({}));
    let flagged = audit["status_contradictions"].as_array().unwrap();
    assert_eq!(flagged.len(), 2, "{audit}");
    let webinars = flagged
        .iter()
        .find(|f| f["path"] == "projects/webinar-series.md")
        .unwrap();
    assert_eq!(
        (
            &webinars["status"],
            &webinars["inferred"],
            &webinars["line"]
        ),
        (&json!("active"), &json!("completed"), &json!(15))
    );
    assert!(
        flagged
            .iter()
            .any(|f| f["path"] == "projects/thesis.md" && f["inferred"] == "active")
    );

    let result = reconcile(
        "chatgpt",
        json!([{"category": "project", "topic": "Pricing model",
                "claim": "Finished the pricing model in October 2026."}]),
    );
    assert_eq!(result["notes"][0]["status"], "completed", "{result}");
    assert!(
        v.read("projects/pricing-model.md")
            .contains("status: completed")
    );
    // A plan for later leaves a project active.
    reconcile(
        "chatgpt",
        json!([{"category": "project", "topic": "Garden planner",
                "claim": "Will be completed in 2027."}]),
    );
    assert!(
        v.read("projects/garden-planner.md")
            .contains("status: active")
    );
}

/// Item 5: a statement keeps when the fact was learned apart from when it happened, and the
/// older one-date tag still reads as the learned date.
#[test]
fn learned_and_effective_dates_stay_separate() {
    let v = Vault::open("webinars", "direct");
    let outline = call("outline read", json!({"path": "projects/webinars.md"}));
    let old = &outline["groups"][0]["statements"][0]["tag"];
    assert_eq!(
        (&old["source"], &old["learned"], &old["effective"]),
        (&json!("chatgpt"), &json!("2025-12"), &json!(null))
    );
    reconcile(
        "Gemini",
        json!([
            {"category": "project", "topic": "Webinars", "learned": "2026-10-02",
             "effective": "2026-09", "claim": "Ran a third webinar on gauge imaging."},
            {"category": "project", "topic": "Webinars", "date": "2026-06",
             "claim": "Invited Dr Osei to speak at the first webinar."},
            // The same fact as the old statement is still a duplicate.
            {"category": "project", "topic": "Webinars", "learned": "2026-10-02",
             "claim": "Held webinars in June and September 2026."},
        ]),
    );
    let note = v.read("projects/webinars.md");
    assert!(note.contains(
        "- Ran a third webinar on gauge imaging. _(gemini · learned 2026-10-02 · effective 2026-09)_"
    ));
    assert!(note.contains(
        "- Invited Dr Osei to speak at the first webinar. _(gemini · effective 2026-06)_"
    ));
    assert!(note.contains("- Held webinars in June and September 2026. _(chatgpt · 2025-12)_"));
    assert_eq!(note.matches("Held webinars").count(), 1);
    let records = call("provenance", json!({"path": "projects/webinars.md"}));
    let third = records["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["statement"] == "Ran a third webinar on gauge imaging.")
        .unwrap()
        .clone();
    assert_eq!(
        (&third["learned"], &third["effective"]),
        (&json!("2026-10-02"), &json!("2026-09"))
    );
}

/// Item 6: profile statements always sit under a category heading. A flat profile from an
/// older import is fixed by the migration, which only stages proposals, even in Direct Edits.
#[test]
fn profile_statements_sit_under_headings() {
    let v = Vault::open("flat", "direct");
    let flat = v.read("profile/core.md");
    let migration = call("migrate", json!({}));
    let staged = migration["staged"].as_array().unwrap();
    assert_eq!(staged.len(), 2, "{migration}");
    assert_eq!(
        v.read("profile/core.md"),
        flat,
        "nothing changes before review"
    );
    let proposals = call("proposals list", json!({}));
    assert!(
        proposals
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["source_ai"] == "editr-migration")
    );
    approve_all();
    let core = v.read("profile/core.md");
    let body = core.split("\n---\n").nth(1).unwrap();
    let opening = body.split("\n## ").next().unwrap();
    assert!(!opening.contains("\n- "), "{core}");
    assert!(
        !core.contains("- editr-migration"),
        "a migration adds no memories: {core}"
    );
    for (heading, text) in [
        ("Identity", "Lives in Porto"),
        ("Academics", "MSc in Marine Biology"),
        ("Relationships", "younger brother, Owen"),
        ("Devices & setup", "MacBook Pro"),
        ("Hobbies & interests", "Pokémon"),
        ("Other", "red bicycle"),
    ] {
        let section = core.split(&format!("## {heading}\n")).nth(1).unwrap_or("");
        let section = section.split("\n## ").next().unwrap();
        assert!(section.contains(text), "{text} not under {heading}: {core}");
    }
    assert!(
        v.read("projects/webinar-series.md")
            .contains("status: completed")
    );
    // Nothing left to migrate.
    assert_eq!(call("migrate", json!({}))["staged"], json!([]));

    // Writers place new statements under a heading too.
    let raw = v.read("profile/preferences.md");
    call(
        "upsert",
        json!({"target_path": "profile/preferences.md", "source_ai": "claude", "reason": "add",
               "content": format!("{}\n- Wants British spelling. _(claude)_\n", raw.trim_end())}),
    );
    let prefs = v.read("profile/preferences.md");
    assert!(
        prefs.contains("## Writing style\n\n- Wants British spelling."),
        "{prefs}"
    );
    let version = call("outline read", json!({"path": "profile/core.md"}))["version"].clone();
    call(
        "outline edit",
        json!({"path": "profile/core.md", "content": json!({"version": version,
            "ops": [{"op": "add", "text": "Has a cousin in Braga."}]}).to_string()}),
    );
    let core = v.read("profile/core.md");
    let family = core.split("## Relationships\n").nth(1).unwrap();
    assert!(
        family
            .split("\n## ")
            .next()
            .unwrap()
            .contains("Has a cousin in Braga."),
        "{core}"
    );
}

/// Item 7: the overview is small and holds no profile, statements and notes carry
/// sensitivity levels, and each MCP client sees only the levels the owner allowed.
#[test]
fn overview_is_lean_and_clients_see_only_their_level() {
    let _v = Vault::open("family", "direct");
    let as_client = |cmd: &str, mut args: serde_json::Value| {
        args["_client"] = json!("Claude-AI");
        editr_engine::commands::run(cmd, &args)
    };
    let overview = as_client("overview", json!({})).unwrap();
    let keys: Vec<_> = overview.as_object().unwrap().keys().cloned().collect();
    assert_eq!(
        keys,
        [
            "memory_map",
            "next",
            "open_questions",
            "preferences",
            "protocol"
        ]
    );
    assert!(
        overview["preferences"]
            .as_str()
            .unwrap()
            .contains("British spelling")
    );
    let text = overview.to_string();
    for absent in ["Porto", "Mara", "surgeon", "Theo", "mara.md"] {
        assert!(!text.contains(absent), "{absent} in {text}");
    }
    assert!(
        overview["memory_map"]
            .as_str()
            .unwrap()
            .contains("Relationships")
    );
    assert!(text.len() < 4000, "overview is {} bytes", text.len());

    // A new client is registered at the default level, normal.
    assert_eq!(
        call("access list", json!({}))["clients"]["claude-ai"],
        "normal"
    );
    let core = as_client("notes read", json!({"path": "profile/core.md"})).unwrap();
    let raw = core["raw"].as_str().unwrap();
    assert!(raw.contains("Porto") && !raw.contains("Mara") && !raw.contains("Theo"));
    let family = as_client(
        "notes read",
        json!({"path": "profile/core.md", "section": "family"}),
    )
    .unwrap();
    assert_eq!(family["text"], "## Relationships\n\n");
    assert!(as_client("notes read", json!({"path": "knowledge/people/mara.md"})).is_err());
    assert_eq!(
        as_client("search", json!({"query": "surgeon"})).unwrap(),
        json!([])
    );
    assert_eq!(
        call("search", json!({"query": "surgeon"}))
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let denied = as_client(
        "upsert",
        json!({"target_path": "profile/core.md", "source_ai": "claude", "reason": "rewrite",
               "content": "# Core profile\n\n## Identity\n\n- Lives in Braga.\n"}),
    );
    assert!(format!("{:#}", denied.unwrap_err()).contains("above your access level"));

    // Personal access shows the sister but not the cousin's grades.
    call(
        "access set",
        json!({"client": "claude-ai", "level": "personal"}),
    );
    let core = as_client("notes read", json!({"path": "profile/core.md"})).unwrap();
    let raw = core["raw"].as_str().unwrap();
    assert!(raw.contains("Mara") && !raw.contains("Theo"));
    assert!(as_client("notes read", json!({"path": "knowledge/people/mara.md"})).is_ok());

    // Agents can file a fact at a level.
    as_client(
        "reconcile",
        json!({"source_ai": "claude", "facts": [{"category": "profile", "section": "identity",
            "topic": "Profile", "claim": "Takes medication for asthma.", "sensitivity": "private"}]}),
    )
    .unwrap();
    let owner = call("notes read", json!({"path": "profile/core.md"}));
    assert!(
        owner["raw"]
            .as_str()
            .unwrap()
            .contains("asthma. _(claude · private)_")
    );
    let mine = as_client("notes read", json!({"path": "profile/core.md"})).unwrap();
    assert!(!mine["raw"].as_str().unwrap().contains("asthma"));
}

/// Item 8: MCP clients get a protocol without steps the server does for them, and the server
/// applies `.editrignore` in every tool.
#[test]
fn server_applies_exclusions_and_serves_a_short_protocol() {
    let v = Vault::open("excluded", "approval");
    let as_client = |cmd: &str, mut args: serde_json::Value| {
        args["_client"] = json!("codex");
        editr_engine::commands::run(cmd, &args)
    };
    let overview = as_client("overview", json!({})).unwrap();
    let protocol = overview["protocol"].as_str().unwrap();
    assert!(!protocol.contains(".editrignore") && !protocol.contains("SHA-256"));
    assert!(!protocol.contains("base_sha256") || protocol.contains("server"));
    // The full protocol keeps the file steps for agents without MCP.
    let agents = v.read("AGENTS.md");
    assert!(agents.contains("Read `.editrignore`") && agents.contains("get_brain_overview"));

    let excluded = "knowledge/health/diagnosis.md";
    let text = overview.to_string();
    assert!(!text.contains("health") && !text.contains("lung"));
    assert_eq!(
        as_client("search", json!({"query": "lung"})).unwrap(),
        json!([])
    );
    for (cmd, args) in [
        ("notes read", json!({"path": excluded})),
        (
            "notes read",
            json!({"path": excluded, "section": "Diagnosis"}),
        ),
        ("provenance", json!({"path": excluded})),
        (
            "upsert",
            json!({"target_path": excluded, "source_ai": "codex", "reason": "edit",
                          "content": "# Diagnosis\n\n- Replaced.\n"}),
        ),
        (
            "delete_memory",
            json!({"path": excluded, "source_ai": "codex", "reason": "remove"}),
        ),
    ] {
        let err = as_client(cmd, args).unwrap_err();
        assert!(format!("{err:#}").contains("excluded"), "{cmd}: {err:#}");
    }
    let filed = as_client(
        "reconcile",
        json!({"source_ai": "codex", "facts": [{"category": "knowledge", "topic": "health/diagnosis",
               "claim": "Has stage 2 lung disease."}]}),
    )
    .unwrap();
    assert!(!filed.to_string().contains("lung disease in 2025"));
    let audit = as_client("audit", json!({})).unwrap();
    assert!(!audit.to_string().contains("health"));
    assert!(
        v.read(excluded)
            .contains("Diagnosed with chronic lung disease")
    );
}

/// Item 9: search returns the matching statement with its path, section and line, ranks
/// statements rather than whole notes, and can match by meaning.
#[test]
fn search_ranks_statements_and_matches_meaning() {
    let _v = Vault::open("search", "direct");
    let hits = call("search", json!({"query": "Team 7 case competition"}));
    let first = &hits[0];
    assert_eq!(first["path"], "projects/case-competition.md", "{hits}");
    assert_eq!(first["heading"], "Overview");
    assert_eq!(first["line"], 17);
    assert_eq!(
        first["text"],
        "Role: Captained Team 7 in the Northfield case competition."
    );
    let pokemon = hits
        .as_array()
        .unwrap()
        .iter()
        .position(|h| h["text"].as_str().unwrap().contains("Pokémon"));
    assert!(pokemon.is_none_or(|i| i > 0), "{hits}");

    // Without meaning, only words count: nothing says pulmonary, COPD or inhaler.
    assert_eq!(
        call("search", json!({"query": "pulmonary COPD inhaler"})),
        json!([])
    );
    call(
        "config set",
        json!({"key": "semantic_search", "value": "true"}),
    );
    if editr_core::embed::vectors(&["probe"]).is_none() {
        eprintln!("The contextual embedding is unavailable on this Mac; skipping meaning.");
        return;
    }
    let hits = call("search", json!({"query": "pulmonary COPD inhaler"}));
    assert_eq!(
        hits[0]["text"], "Was treated for a lung condition in 2024.",
        "{hits}"
    );
    assert_eq!(hits[0]["match"], "meaning");
    let laptop = call("search", json!({"query": "laptop"}));
    assert!(
        laptop[0]["text"].as_str().unwrap().contains("MacBook"),
        "{laptop}"
    );
    // Word matches still lead when they exist.
    let hits = call("search", json!({"query": "Team 7 case competition"}));
    assert_eq!(hits[0]["path"], "projects/case-competition.md");
}

/// Item 10: an agent can replace its own pending proposal, list pending proposals, and the
/// review queue shows when two proposals change the same note.
#[test]
fn proposals_can_be_replaced_and_listed() {
    let v = Vault::open("captain", "approval");
    let upsert = |source: &str, content: &str, supersedes: Option<&str>| {
        call(
            "upsert",
            json!({"target_path": "knowledge/prism.md", "source_ai": source, "reason": "Record optics",
                   "content": content, "supersedes": supersedes}),
        )
    };
    let first = upsert("claude", "# Prism\n\n- Splits light into colours.\n", None);
    let first_id = first["proposal_id"].as_str().unwrap().to_owned();
    // Another AI cannot withdraw Claude's proposal.
    let err = fails(
        "upsert",
        json!({"target_path": "knowledge/prism.md", "source_ai": "gemini", "reason": "Fix",
               "content": "# Prism\n", "supersedes": first_id}),
    );
    assert!(err.contains("Only claude can replace"), "{err}");
    assert_eq!(
        call("proposals list", json!({})).as_array().unwrap().len(),
        1
    );
    // Two pending proposals that change the same note point at each other.
    upsert(
        "gemini",
        "# Prism

- A glass block.
",
        None,
    );
    let queue = call("proposals list", json!({}));
    assert_eq!(queue.as_array().unwrap().len(), 2);
    assert!(
        queue
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["same_target"].as_array().unwrap().len() == 1)
    );
    let gemini = queue
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["source_ai"] == "gemini")
        .unwrap()["proposal_id"]
        .clone();
    call("proposals reject", json!({"id": gemini}));

    let second = upsert(
        "claude",
        "# Prism\n\n- Splits white light into a spectrum.\n",
        Some(&first_id),
    );
    let second_id = second["proposal_id"].as_str().unwrap().to_owned();
    let pending = call("proposals pending", json!({}));
    let pending = pending.as_array().unwrap();
    assert_eq!(
        pending.len(),
        1,
        "the replaced proposal is hidden: {pending:?}"
    );
    assert_eq!(pending[0]["proposal_id"], second_id);
    assert_eq!(pending[0]["target_path"], "knowledge/prism.md");
    assert_eq!(pending[0]["reason"], "Record optics");
    assert_eq!(pending[0]["age"], "0 hours");
    assert!(pending[0].get("raw").is_none());
    assert!(fails("proposals approve", json!({"id": first_id})).contains("replaced by"));
    call("proposals approve", json!({"id": second_id}));
    assert!(v.read("knowledge/prism.md").contains("spectrum"));
    assert!(
        !v.root
            .join(format!("_inbox/proposals/{first_id}.md"))
            .exists()
    );
    assert_eq!(call("proposals list", json!({})), json!([]));

    // In Direct Edits the correction applies at once and the old proposal is withdrawn.
    let staged = upsert("claude", "# Prism\n\n- Bends light.\n", None)["proposal_id"].clone();
    call(
        "config set",
        json!({"key": "write_mode", "value": "direct"}),
    );
    upsert(
        "claude",
        "# Prism\n\n- Bends and splits light.\n",
        staged.as_str(),
    );
    assert_eq!(call("proposals list", json!({})), json!([]));
    assert!(v.read("knowledge/prism.md").contains("Bends and splits"));
}

/// Item 11: the audit reports specific problems with paths and lines, and can stage a fix
/// proposal for the ones a rule can fix.
#[test]
fn audit_reports_specific_problems_and_stages_fixes() {
    let v = Vault::open("messy", "direct");
    let audit = call("audit", json!({}));
    let findings = audit["findings"].as_array().unwrap().clone();
    let find = |kind: &str, path: &str| -> Vec<serde_json::Value> {
        findings
            .iter()
            .filter(|f| f["kind"] == kind && f["path"] == path)
            .cloned()
            .collect()
    };
    let core = "profile/core.md";
    assert_eq!(find("outside_heading", core)[0]["line"], 15, "{audit}");
    let dup = &find("near_duplicate", core)[0];
    assert_eq!(
        (&dup["line"], &dup["duplicate_of_line"]),
        (&json!(20), &json!(19))
    );
    let person = &find("ambiguous_person", core)[0];
    assert_eq!(person["line"], 25);
    assert!(person["message"].as_str().unwrap().contains("Owen"));
    assert_eq!(find("combined_statement", core)[0]["line"], 29);
    let dates = find("date_anomaly", core);
    assert_eq!(dates.len(), 1, "a plan is not an anomaly: {dates:?}");
    assert_eq!(dates[0]["line"], 34);
    let webinars = "projects/webinars.md";
    assert_eq!(find("status_contradiction", webinars)[0]["line"], 15);
    assert!(
        find("date_anomaly", webinars)[0]["message"]
            .as_str()
            .unwrap()
            .contains("2026-09")
    );
    let gauge = &find("combined_statement", "projects/tide-gauge-viewer.md")[0];
    assert_eq!(
        gauge["fixable"], false,
        "part of it belongs in another note"
    );
    let related = &find("missing_related", "projects/msc-applications.md")[0];
    assert_eq!(related["related_path"], "projects/northgate-scholarship.md");
    assert_eq!(audit["counts"]["near_duplicate"], 1, "{}", audit["counts"]);

    // Fixes are staged for review, even in Direct Edits.
    let before = v.read(core);
    let fixed = call("audit", json!({"stage_fixes": true}));
    let staged: Vec<_> = fixed["staged"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["path"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(staged, [core, "projects/msc-applications.md", webinars]);
    assert_eq!(v.read(core), before);
    approve_all();
    let core_text = v.read(core);
    assert!(core_text.contains("## Other\n\n- Owns a red bicycle."));
    assert_eq!(core_text.matches("Northgate").count(), 1);
    assert!(core_text.contains("- Plays the piano. _(chatgpt · learned 2026-01)_"));
    assert!(core_text.contains("- Speaks fluent Japanese. _(chatgpt · learned 2026-01)_"));
    assert!(v.read(webinars).contains("status: completed"));
    assert!(
        v.read("projects/msc-applications.md")
            .contains("[[projects/northgate-scholarship|Northgate scholarship]]")
    );
    let after = call("audit", json!({}));
    let left: BTreeSet<_> = after["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["kind"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        left,
        BTreeSet::from(
            ["ambiguous_person", "combined_statement", "date_anomaly"].map(String::from)
        ),
        "{after}"
    );
}

/// Item 12: thin notes become a short list of questions in the overview.
#[test]
fn weak_notes_become_open_questions() {
    let v = Vault::open("messy", "direct");
    v.write(
        "projects/garden.md",
        "---\ntitle: Garden planner\ntype: project\nconfidence: verified\n---\n# Garden planner\n\n- Plans beds by season.\n- Tracks watering.\n",
    );
    let overview = call("overview", json!({}));
    let questions = overview["open_questions"].as_array().unwrap();
    let paths: Vec<_> = questions
        .iter()
        .map(|q| q["path"].as_str().unwrap())
        .collect();
    // Single-fact notes first, then inferred notes with more facts; verified notes and the
    // profile never.
    assert_eq!(
        paths,
        [
            "projects/northgate-scholarship.md",
            "projects/tide-gauge-viewer.md",
            "projects/webinars.md",
            "projects/msc-applications.md"
        ],
        "{questions:?}"
    );
    assert_eq!(questions[0]["reason"], "one fact");
    assert!(
        questions[0]["question"]
            .as_str()
            .unwrap()
            .starts_with("What else should I know about Northgate scholarship?")
    );
    assert_eq!(questions[3]["reason"], "inferred");
    for i in 0..12 {
        v.write(
            &format!("knowledge/topic-{i}.md"),
            &format!("# Topic {i}\n\n- One fact.\n"),
        );
    }
    call("sync", json!({}));
    let many = call("overview", json!({}))["open_questions"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(many, editr_engine::overview::QUESTIONS);
}

/// Item 13: confirm_memory marks a statement verified with the owner as its source, adds
/// the details they gave, and keeps the earlier source as provenance.
#[test]
fn confirming_a_memory_records_the_owner() {
    let v = Vault::open("captain", "direct");
    let path = "projects/case-competition.md";
    let missing = fails(
        "confirm",
        json!({"path": path, "statement": "Won a chess tournament.", "source_ai": "claude"}),
    );
    assert!(missing.contains("No statement like that"), "{missing}");
    let result = call(
        "confirm",
        json!({"path": path, "statement": "Was team captain in a case competition",
               "details": ["Team 7 placed second at Northfield in March 2026."],
               "source_ai": "Claude"}),
    );
    assert_eq!(
        (&result["verified"], &result["added"]),
        (&json!(true), &json!(1))
    );
    let today = editr_core::storage::today();
    let note = v.read(path);
    assert!(note.contains(&format!(
        "- Was team captain in a case competition. _(user · learned {today} · verified)_\n- Team 7 placed second at Northfield in March 2026. _(user · learned {today} · verified)_"
    )), "{note}");
    assert!(note.contains("confidence: verified") && note.contains("- user"));
    let records = call("provenance", json!({"path": path}));
    let records = records["records"].as_array().unwrap();
    assert!(records.iter().any(|r| r["source"] == "user"
        && r["via"] == "claude"
        && r["statement"] == "Was team captain in a case competition."));
    assert!(
        records.iter().any(|r| r["source"] == "imported"),
        "{records:?}"
    );

    // In Approval Queue mode the confirmation waits for review.
    call(
        "config set",
        json!({"key": "write_mode", "value": "approval"}),
    );
    let staged = call(
        "confirm",
        json!({"path": path, "statement": "Team 7 placed second at Northfield in March 2026.",
               "text": "Team 7 placed third of 32 at Northfield in March 2026.",
               "source_ai": "gemini"}),
    );
    assert_eq!(staged["staged"], true);
    assert!(staged["proposal_id"].is_string());
    assert!(!v.read(path).contains("second of 40"));
}

/// Item 14: one call saves a dated session summary in the journal.
#[test]
fn a_session_summary_is_one_call() {
    let v = Vault::open("captain", "direct");
    let result = call(
        "session save",
        json!({"source_ai": "claude", "conversation": "Thesis planning",
               "summary": ["Decided to submit the thesis in June 2027.", "- Will ask Iris to review chapter 2."],
               "topics": ["Case competition"]}),
    );
    let today = editr_core::storage::today();
    // Filed in the note for the session's topic, dated in each statement's tag: no date note.
    let path = "projects/case-competition.md";
    assert_eq!(result["new"], 2, "{result}");
    assert!(v.read(&format!("journal/{today}.md")).is_empty());
    let entry = v.read(path);
    assert!(
        entry.contains("- Decided to submit the thesis in June 2027. _(claude"),
        "{entry}"
    );
    assert!(
        entry.contains("- Will ask Iris to review chapter 2."),
        "{entry}"
    );
    assert!(entry.contains(&today), "{entry}");
    // Saving the same summary again changes nothing.
    let again = call(
        "session save",
        json!({"source_ai": "claude", "summary": "Decided to submit the thesis in June 2027.",
               "topics": ["Case competition"]}),
    );
    assert_eq!(again["duplicate"], 1);
    let records = call("provenance", json!({"path": path}));
    assert!(
        records["records"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["conversation"] == "Thesis planning")
    );
    assert!(
        fails(
            "session save",
            json!({"source_ai": "claude", "summary": []})
        )
        .contains("at least one")
    );
}

/// Item 15: the app's outline shows, for each statement, which AI recorded it, its dates and
/// the evidence behind it.
#[test]
fn outline_reads_carry_provenance_for_the_app() {
    let _v = Vault::open("captain", "direct");
    call(
        "reconcile",
        json!({"source_ai": "gemini", "conversation": "Weekend plans", "facts": [
            {"category": "project", "topic": "Case competition", "learned": "2026-10-04",
             "effective": "2026-03", "claim": "Presented the pricing model to the judges.",
             "excerpt": "we presented our pricing model to the judges in March"}]}),
    );
    let outline = call(
        "outline read",
        json!({"path": "projects/case-competition.md"}),
    );
    let statements: Vec<_> = outline["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["statements"].as_array().unwrap().clone())
        .collect();
    let presented = statements
        .iter()
        .find(|s| s["text"] == "Presented the pricing model to the judges.")
        .unwrap();
    assert_eq!(presented["tag"]["source"], "gemini");
    assert_eq!(presented["tag"]["learned"], "2026-10-04");
    assert_eq!(presented["tag"]["effective"], "2026-03");
    let evidence = &presented["evidence"][0];
    assert_eq!(evidence["conversation"], "Weekend plans");
    assert_eq!(
        evidence["excerpt"],
        "we presented our pricing model to the judges in March"
    );
    let older = statements
        .iter()
        .find(|s| s["text"] == "Was team captain in a case competition.")
        .unwrap();
    assert_eq!(older["tag"]["source"], "imported");
    assert_eq!(older["evidence"], json!([]));
}

/// Approve All approves every pending proposal, oldest first, and leaves one whose note
/// changed since it was made for the owner to look at.
#[test]
fn approve_all_applies_every_pending_proposal() {
    let v = Vault::open("captain", "approval");
    let upsert = |path: &str, source: &str, content: &str| {
        call(
            "upsert",
            json!({"target_path": path, "source_ai": source, "reason": "Add", "content": content}),
        )
    };
    upsert(
        "knowledge/prism.md",
        "claude",
        "# Prism\n\n- Splits light.\n",
    );
    upsert(
        "knowledge/lens.md",
        "gemini",
        "# Lens\n\n- Focuses light.\n",
    );
    let first = upsert(
        "knowledge/mirror.md",
        "claude",
        "# Mirror\n\n- Reflects light.\n",
    );
    std::thread::sleep(std::time::Duration::from_millis(5));
    let second = upsert(
        "knowledge/mirror.md",
        "codex",
        "# Mirror\n\n- A polished surface.\n",
    );
    let result = call("proposals approve-all", json!({}));
    assert_eq!(result["approved"], 3, "{result}");
    let failed = result["failed"].as_array().unwrap();
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["proposal_id"], second["proposal_id"]);
    assert!(
        failed[0]["error"]
            .as_str()
            .unwrap()
            .contains("changed since")
    );
    assert!(
        v.read("knowledge/mirror.md").contains("Reflects light"),
        "oldest first: {first}"
    );
    assert!(v.read("knowledge/prism.md").contains("Splits light"));
    let left = call("proposals list", json!({}));
    assert_eq!(left.as_array().unwrap().len(), 1);
    assert_eq!(call("proposals approve-all", json!({}))["approved"], 0);
}

/// Each AI can be given brief, standard or full detail when it reads. Notes are always saved
/// in full, so the full version stays as the backup.
#[test]
fn detail_levels_change_reads_not_notes() {
    let v = Vault::open("captain", "direct");
    let as_client = |cmd: &str, mut args: serde_json::Value| {
        args["_client"] = json!("Claude-AI");
        editr_engine::commands::run(cmd, &args).unwrap()
    };
    as_client(
        "reconcile",
        json!({"source_ai": "claude", "conversation": "Prep", "facts": [
            {"category": "project", "topic": "Case competition", "learned": "2026-03",
             "claim": "Placed third out of 32 teams.",
             "excerpt": "we placed second out of the 40 teams that entered"}]}),
    );
    let path = "projects/case-competition.md";
    let saved = v.read(path);
    assert!(saved.contains("- Placed third out of 32 teams. _(claude · learned 2026-03)_"));

    // Standard is the default: the note as saved.
    let standard = as_client("notes read", json!({"path": path}));
    assert_eq!(standard["raw"], saved);
    assert!(standard.get("sources").is_none());

    call(
        "detail set",
        json!({"client": "claude-ai", "level": "brief"}),
    );
    let brief = as_client("notes read", json!({"path": path}));
    let text = brief["text"].as_str().unwrap();
    assert_eq!(brief["detail"], "brief");
    assert!(text.contains("- Placed third out of 32 teams.\n"), "{text}");
    assert!(!text.contains("_(") && !text.contains("sources:"), "{text}");
    assert!(text.len() < saved.len() / 2, "brief is much shorter");

    call(
        "detail set",
        json!({"client": "claude-ai", "level": "full"}),
    );
    let full = as_client("notes read", json!({"path": path}));
    assert_eq!(full["raw"], saved);
    assert!(
        full["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["excerpt"] == "we placed second out of the 40 teams that entered")
    );

    // Reading never changes the note, and the owner always reads it as saved.
    assert_eq!(v.read(path), saved);
    assert!(
        call("notes read", json!({"path": path}))
            .get("sources")
            .is_none()
    );
    let listed = call("access list", json!({}));
    assert_eq!(listed["detail"]["claude-ai"], "full");
    assert_eq!(listed["default_detail"], "standard");
    assert!(
        fails("detail set", json!({"client": "x", "level": "huge"}))
            .contains("brief, standard or full")
    );
}

/// WavR chats can be saved into the memory folder, listed, continued, renamed, moved between
/// projects and deleted. AIs cannot read them through EditR's tools.
#[test]
fn wavr_chats_are_saved_and_organized() {
    let v = Vault::open("captain", "approval");
    let posts = json!([
        {"id": 1, "sender": "You", "kind": "owner", "date": "2026-11-26T03:00:00Z",
         "message": "Make a Windows version."},
        {"id": 2, "sender": "Codex", "kind": "ai", "date": "2026-11-26T03:01:00Z",
         "message": "Starting with the engine."},
    ]);
    let save = |input: serde_json::Value| call("chats save", json!({"content": input.to_string()}));
    let saved = save(json!({"title": "Windows port", "project": "EditR", "posts": posts}));
    let id = saved["id"].as_str().unwrap().to_owned();
    let path = saved["path"].as_str().unwrap().to_owned();
    assert!(path.starts_with("_chats/editr/windows-port-"), "{path}");
    let text = v.read(&path);
    assert!(text.contains("# Windows port") && text.contains("Make a Windows version."));
    // Saving needs no review: chats are not memories.
    assert_eq!(call("proposals list", json!({})), json!([]));

    let list = call("chats list", json!({}));
    assert_eq!(list[0]["title"], "Windows port");
    assert_eq!(list[0]["project"], "EditR");
    assert_eq!(list[0]["participants"], json!(["Codex"]));

    // A continued chat saves over the same chat.
    let mut more = posts.as_array().unwrap().clone();
    more.push(
        json!({"id": 3, "sender": "You", "kind": "owner", "date": "2026-11-26T04:00:00Z",
        "message": "How is it going?"}),
    );
    let again = save(json!({"id": id, "title": "Windows port", "project": "EditR", "posts": more}));
    assert_eq!(again["id"], id.as_str());
    let read = call("chats read", json!({"id": id}));
    assert_eq!(read["messages"].as_array().unwrap().len(), 3);
    assert_eq!(read["messages"][2]["message"], "How is it going?");
    assert_eq!(call("chats list", json!({})).as_array().unwrap().len(), 1);

    let renamed = call(
        "chats rename",
        json!({"id": id, "title": "Windows app plan"}),
    );
    let renamed_path = renamed["path"].as_str().unwrap();
    assert!(renamed_path.starts_with("_chats/editr/windows-app-plan-"));
    assert!(!v.root.join(&path).exists());
    let moved = call("chats move", json!({"id": id, "project": "Ports"}));
    assert!(moved["path"].as_str().unwrap().starts_with("_chats/ports/"));
    assert!(
        !v.root.join("_chats/editr").exists(),
        "empty project folders are removed"
    );
    assert_eq!(
        call(
            "chats rename-project",
            json!({"from": "Ports", "to": "Platforms"})
        )["moved"],
        1
    );
    let now = call("chats read", json!({"id": id}));
    assert_eq!(now["project"], "Platforms");
    let now_path = now["path"].as_str().unwrap().to_owned();

    // Not readable through the AI tools, and hidden when the owner excludes them.
    assert!(
        fails("notes read", json!({"path": now_path})).contains("Choose a visible Markdown file")
    );
    v.write(".editrignore", "_chats/\n");
    call("sync", json!({}));
    assert_eq!(call("chats list", json!({})), json!([]));
    v.write(".editrignore", "");
    call("sync", json!({}));

    call("chats delete", json!({"id": id}));
    assert_eq!(call("chats list", json!({})), json!([]));
    assert!(fails("chats read", json!({"id": id})).contains("no longer saved"));
    assert!(
        fails(
            "chats save",
            json!({"content": json!({"title": "x", "posts": []}).to_string()})
        )
        .contains("nothing in this chat")
    );
}

/// A date is never a category, branch or note. Tidy Up moves dated map places, dated profile
/// headings and notes named for a date into real categories, and stages every change.
#[test]
fn tidy_up_refiles_dates_into_categories() {
    let v = Vault::open("dated", "direct");
    let result = call("migrate", json!({}));
    let staged = result["staged"].as_array().unwrap();
    assert!(!staged.is_empty(), "{result}");
    // Nothing changes until the owner approves, even in direct mode.
    assert!(v.read("journal/2026-11-28.md").contains("sail"));
    for p in call("proposals list", json!({})).as_array().unwrap() {
        call("proposals approve", json!({"id": p["proposal_id"]}));
    }
    // The dated note is gone; its statements joined real notes with their dates kept.
    assert!(v.read("journal/2026-11-28.md").is_empty());
    let project = v.read("projects/tide-gauge-viewer.md");
    assert!(
        project.contains("Shipped the tide-gauge viewer's first release.")
            && project.contains("2026-11-28"),
        "{project}"
    );
    assert!(
        project.contains("branch: Projects / Software") && !project.contains("2026 /"),
        "{project}"
    );
    let core = v.read("profile/core.md");
    assert!(
        core.contains("Started learning to sail.") && core.contains("personal"),
        "{core}"
    );
    assert!(
        !core.contains("### 2025") && !core.contains("## March 2026"),
        "{core}"
    );
    assert!(
        core.contains("- Finished a diving course.") && core.contains("- Moved to Porto."),
        "{core}"
    );
    // The map shows categories, never dates.
    let map = call("map read", json!({}));
    let text = map.to_string();
    assert!(
        !text.contains("\"2026\"")
            && !text.contains("2026-11-28\",\"children")
            && !text.contains("March 2026"),
        "{text}"
    );
    // A second Tidy Up finds nothing left to do.
    assert!(
        call("migrate", json!({}))["staged"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

/// Renaming a note to change only its capitals works on Windows and the Mac, whose file systems
/// ignore case, and a name that differs from another note only in capitals is refused.
#[test]
#[cfg(windows)]
fn renames_that_change_only_capitals() {
    let v = Vault::open("", "direct");
    call(
        "notes write",
        json!({"path": "knowledge/rust tips.md", "content": "---\ntitle: Rust tips\n---\n# Rust tips\n"}),
    );
    call(
        "notes write",
        json!({"path": "knowledge/other.md", "content": "---\ntitle: Other\n---\n# Other\n"}),
    );
    call(
        "notes rename",
        json!({"from": "knowledge/rust tips.md", "to": "knowledge/Rust Tips.md"}),
    );
    let names: Vec<String> = std::fs::read_dir(v.root.join("knowledge"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(names.contains(&"Rust Tips.md".to_owned()), "{names:?}");
    assert!(!names.contains(&"rust tips.md".to_owned()), "{names:?}");
    assert!(v.read("knowledge/Rust Tips.md").contains("# Rust tips"));
    let refused = fails(
        "notes rename",
        json!({"from": "knowledge/other.md", "to": "knowledge/RUST TIPS.md"}),
    );
    assert!(refused.contains("already exists"), "{refused}");
    assert!(v.read("knowledge/other.md").contains("# Other"));
}

/// One vault opens on Windows and the Mac: a note keeps the line endings it has, a byte-order mark
/// is read past and never written, and names one of the two systems can't store are refused.
#[test]
#[cfg(windows)]
fn notes_stay_readable_on_windows_and_the_mac() {
    let v = Vault::open("", "direct");
    v.write(
        "knowledge/windows.md",
        "---\r\ntitle: Windows\r\n---\r\n# Windows\r\n",
    );
    call(
        "notes write",
        json!({"path": "knowledge/windows.md", "content": "---\ntitle: Windows\n---\n# Windows\n\nMore.\n"}),
    );
    assert_eq!(
        v.read("knowledge/windows.md"),
        "---\r\ntitle: Windows\r\n---\r\n# Windows\r\n\r\nMore.\r\n"
    );

    call(
        "notes write",
        json!({"path": "knowledge/new.md", "content": "\u{feff}---\ntitle: New\n---\n# New\n"}),
    );
    assert_eq!(v.read("knowledge/new.md"), "---\ntitle: New\n---\n# New\n");
    v.write(
        "knowledge/notepad.md",
        "\u{feff}---\ntitle: From Notepad\n---\n# From Notepad\n",
    );
    let (meta, _) = editr_core::storage::parse(&v.read("knowledge/notepad.md")).unwrap();
    assert_eq!(meta["title"], "From Notepad");

    for bad in [
        "knowledge/a:b.md",
        "knowledge/what?.md",
        "knowledge/CON.md",
        "knowledge/trailing. .md ",
    ] {
        fails("notes write", json!({"path": bad, "content": "# Bad\n"}));
    }
    fails(
        "notes rename",
        json!({"from": "knowledge/new.md", "to": "knowledge/new|old.md"}),
    );
    assert!(v.read("knowledge/new.md").contains("# New"));
}

/// The app deletes attachment copies no saved chat names: the engine lists the ones still named.
#[test]
fn saved_chats_list_the_attachments_they_still_use() {
    let _v = Vault::open("", "direct");
    let hash = "a".repeat(64);
    let posts = json!([
        {"id": 1, "sender": "You", "kind": "owner", "date": "2026-12-19T03:00:00Z", "message": "Here's the plan.",
         "attachments": [{"name": "plan.png", "kind": "picture", "size": 10, "sha256": hash}]},
    ]);
    let saved = call(
        "chats save",
        json!({"content": json!({"title": "Plan", "posts": posts}).to_string()}),
    );
    let used = call("chats attachments", json!({}));
    assert_eq!(used, json!({"sha256": [hash], "complete": true}));
    call("chats delete", json!({"id": saved["id"]}));
    assert_eq!(call("chats attachments", json!({}))["sha256"], json!([]));
}
