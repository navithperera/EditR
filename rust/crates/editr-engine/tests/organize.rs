//! The organizer files facts into the memory structure with one change per note.
use editr_engine::commands::run;
use serde_json::{Value, json};
use std::fs;

fn call(cmd: &str, args: Value) -> Value {
    run(cmd, &args).unwrap_or_else(|e| panic!("{cmd}: {e:#}"))
}
fn organize(source: &str, facts: Value) -> Value {
    call(
        "organize apply",
        json!({"content": json!({"source_ai": source, "facts": facts}).to_string()}),
    )
}
fn approve_all() {
    for p in call("proposals list", json!({})).as_array().unwrap() {
        call("proposals approve", json!({"id": p["proposal_id"]}));
    }
}

// One test: the engine reads EDITR_SUPPORT_DIR from the process environment.
#[test]
fn organizes_imports_into_the_memory_structure() {
    let dir = tempfile::TempDir::new().unwrap();
    unsafe { std::env::set_var("EDITR_SUPPORT_DIR", dir.path().join("Support")) };
    let vault = dir.path().join("Brain");
    call(
        "vault init",
        json!({"path": vault.to_str().unwrap(), "name": "Test"}),
    );

    // A ChatGPT import in Approval Queue mode stages exactly one proposal per note.
    let facts = json!([
        {"kind": "profile", "subject": "Alex", "claim": "Alex works at Lumen Studio as a senior designer.", "date": "2026-06-02"},
        {"kind": "profile", "subject": "Alex", "claim": "Alex left Lumen Studio and became an independent consultant.",
         "date": "2026-10", "decision": "update", "replaces": "Alex works at Lumen Studio as a senior designer."},
        {"kind": "preference", "subject": "Preferences", "claim": "Prefers concise answers with bullet points."},
        {"kind": "preference", "subject": "Preferences", "claim": "Wants British spelling in all writing."},
        {"kind": "project", "subject": "EditR", "claim": "EditR is a macOS app for AI memories.", "related": ["Priya"]},
        {"kind": "person", "subject": "Priya", "claim": "Priya reviews EditR designs.", "source_item": "Priya is Alex's mentor and reviews EditR designs."},
        {"kind": "knowledge", "subject": "knowledge", "claim": "Spaced repetition helps Alex study Japanese."},
        {"kind": "journal", "subject": "EditR", "claim": "Shipped EditR 0.2.0.", "date": "2026-11-18"},
    ]);
    let plan = call(
        "organize plan",
        json!({"content": json!({"facts": facts}).to_string()}),
    );
    assert_eq!(plan["routes"][4], "projects/editr.md");
    let result = organize("ChatGPT", facts);
    assert_eq!(
        (result["new"].as_i64(), result["updated"].as_i64()),
        (Some(7), Some(1)),
        "{result}"
    );
    let proposals = call("proposals list", json!({}));
    let mut targets: Vec<_> = proposals
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["target_path"].as_str().unwrap().to_owned())
        .collect();
    targets.sort();
    assert_eq!(
        targets,
        [
            "knowledge/people/priya.md",
            "knowledge/spaced-repetition-helps-alex.md",
            "profile/core.md",
            "profile/preferences.md",
            "projects/editr.md",
        ]
    );
    assert!(
        !vault.join("projects/editr.md").exists(),
        "staged, not written"
    );

    // A second import before review merges into the same pending proposal instead of a rival one.
    organize(
        "gemini",
        json!([
            {"kind": "profile", "subject": "Alex", "claim": "Alex lives in Porto, Portugal."},
            {"kind": "preference", "claim": "Prefers concise answers with bullet points."},
        ]),
    );
    let pending: Vec<_> = call("proposals list", json!({}))
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["target_path"] == "profile/core.md")
        .cloned()
        .collect();
    assert_eq!(pending.len(), 1);
    approve_all();
    assert!(
        call("proposals list", json!({}))
            .as_array()
            .unwrap()
            .is_empty()
    );

    // Re-importing a statement that is now history does not bring it back.
    let back = organize(
        "chatgpt",
        json!([{"kind": "profile", "claim": "Alex works at Lumen Studio as a senior designer."}]),
    );
    assert_eq!(back["duplicate"], 1, "{back}");
    let core = fs::read_to_string(vault.join("profile/core.md")).unwrap();
    assert!(
        core.contains(
            "- Alex left Lumen Studio and became an independent consultant. _(chatgpt · effective 2026-10)_"
        ),
        "{core}"
    );
    assert!(
        core.contains("## History\n\n- Until 2026-10: Alex works at Lumen Studio"),
        "{core}"
    );
    assert!(
        core.contains("Alex lives in Porto, Portugal. _(gemini)_"),
        "{core}"
    );
    assert_eq!(core.matches("## History").count(), 1);
    assert!(
        core.contains("- chatgpt") && core.contains("- gemini"),
        "sources: {core}"
    );
    let prefs = fs::read_to_string(vault.join("profile/preferences.md")).unwrap();
    assert_eq!(
        prefs.matches("Prefers concise answers").count(),
        1,
        "{prefs}"
    );
    let editr = fs::read_to_string(vault.join("projects/editr.md")).unwrap();
    assert!(
        editr.contains("title: EditR")
            && editr.contains("## Related\n\n- [[knowledge/people/priya|Priya]]"),
        "{editr}"
    );
    let priya = fs::read_to_string(vault.join("knowledge/people/priya.md")).unwrap();
    assert!(
        priya.contains("[[projects/editr|EditR]]")
            && priya.contains("- person")
            && priya.contains("branch: Relationships / Mentors"),
        "{priya}"
    );
    // The dated event joined the EditR note with its date in the tag; no date note exists.
    assert!(!vault.join("journal/2026-11-18.md").exists());
    let editr = fs::read_to_string(vault.join("projects/editr.md")).unwrap();
    assert!(
        editr.contains("Shipped EditR 0.2.0.") && editr.contains("2026-11-18"),
        "{editr}"
    );
    let links = call("atlas links", json!({}));
    assert!(
        links
            .as_array()
            .unwrap()
            .contains(&json!(["projects/editr.md", "knowledge/people/priya.md"]))
    );

    // Re-importing is idempotent; conflicts go to the conflict queue in Direct Edits mode.
    call(
        "config set",
        json!({"key": "write_mode", "value": "direct"}),
    );
    let again = organize(
        "claude",
        json!([
            {"kind": "project", "subject": "editr", "claim": "EditR is a macOS app for AI memories."},
            {"kind": "project", "subject": "EditR", "claim": "EditR is written in Go.", "decision": "conflict",
             "replaces": "EditR is a macOS app for AI memories."},
            {"kind": "project", "subject": "Garden planner", "claim": "Garden planner is paused.", "date": "2026-08"},
        ]),
    );
    assert_eq!(
        (
            again["duplicate"].as_i64(),
            again["conflict"].as_i64(),
            again["new"].as_i64()
        ),
        (Some(1), Some(1), Some(1)),
        "{again}"
    );
    assert!(vault.join("projects/garden-planner.md").exists());
    assert_eq!(
        call("conflicts list", json!({})).as_array().unwrap().len(),
        1
    );

    // The MCP tool shape: topic and no category still works, defaulting to knowledge.
    let mcp = call(
        "reconcile",
        json!({"source_ai": "perplexity", "facts": [{"topic": "Lens", "claim": "A lens focuses light.", "date": null}]}),
    );
    assert_eq!(mcp["new"], 1);
    assert!(vault.join("knowledge/lens.md").exists());

    // Inbox dumps can be listed, read and archived after organizing.
    let dump = call("dump", json!({"content": "raw export"}));
    let path = dump["path"].as_str().unwrap();
    assert_eq!(call("dumps list", json!({})).as_array().unwrap().len(), 1);
    assert_eq!(
        call("dumps read", json!({"path": path}))["raw"],
        "raw export"
    );
    call("dumps archive", json!({"path": path}));
    assert!(call("dumps list", json!({})).as_array().unwrap().is_empty());
    assert!(run("dumps read", &json!({"path": "profile/core.md"})).is_err());

    // Profile facts go under topic sections, in display order, and the Atlas sees them.
    organize(
        "chatgpt",
        json!([
            {"kind": "profile", "section": "family", "claim": "Has a younger brother."},
            {"kind": "profile", "section": "education", "claim": "Studies marine biology."},
            {"kind": "preference", "section": "writing", "claim": "Prefers British spelling."},
            {"kind": "preference", "section": "family", "claim": "Prefers short replies."},
        ]),
    );
    let core = fs::read_to_string(vault.join("profile/core.md")).unwrap();
    let edu = core.find("## Academics").expect(&core);
    let family = core.find("## Relationships").expect(&core);
    assert!(
        edu < family && family < core.find("## History").unwrap(),
        "{core}"
    );
    let prefs = fs::read_to_string(vault.join("profile/preferences.md")).unwrap();
    assert!(
        prefs.find("## Writing style").unwrap() < prefs.find("- Prefers British spelling.").unwrap()
            && prefs.find("- Prefers British spelling.").unwrap() < prefs.find("## Formatting").unwrap()
            // A preference without a category goes where its words say.
            && prefs.find("## Writing style").unwrap() < prefs.find("- Wants British spelling").unwrap()
            && prefs.find("## Other").unwrap() < prefs.find("- Prefers short replies.").unwrap(),
        "{prefs}"
    );
    let sections = call("dashboard", json!({"include_links": "true"}))["sections"].clone();
    assert!(
        sections
            .as_array()
            .unwrap()
            .contains(&json!({"path": "profile/core.md", "heading": "Relationships", "count": 1})),
        "{sections}"
    );

    // The Atlas outline: read, then edit against the version it showed.
    let outline = call("outline read", json!({"path": "profile/core.md"}));
    let headings: Vec<_> = outline["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["heading"].clone())
        .collect();
    assert_eq!(headings[0], Value::Null);
    assert!(headings.contains(&json!("Academics")));
    let edit = |path: &str, version: &Value, ops: Value| {
        call(
            "outline edit",
            json!({"path": path, "content": json!({"version": version, "ops": ops}).to_string()}),
        )
    };
    edit(
        "profile/core.md",
        &outline["version"],
        json!([
            {"op": "add", "section": "Family & relationships", "text": "Visits family in Porto."},
            {"op": "rename_section", "section": "Academics", "heading": "Studies"},
        ]),
    );
    assert!(run("outline edit", &json!({"path": "profile/core.md", "content": json!({"version": outline["version"], "ops": [{"op": "add", "text": "x"}]}).to_string()})).is_err(), "stale version");
    let core = fs::read_to_string(vault.join("profile/core.md")).unwrap();
    assert!(
        core.contains("## Studies") && core.contains("- Visits family in Porto. _(user · "),
        "{core}"
    );

    // In Approval Queue mode, successive edits build on one pending proposal per note.
    call(
        "config set",
        json!({"key": "write_mode", "value": "approval"}),
    );
    let first = call("outline read", json!({"path": "profile/core.md"}));
    edit(
        "profile/core.md",
        &first["version"],
        json!([{"op": "add", "section": "Studies", "text": "Takes an evening Japanese class."}]),
    );
    let second = call("outline read", json!({"path": "profile/core.md"}));
    assert_eq!(second["pending"], true);
    edit(
        "profile/core.md",
        &second["version"],
        json!([{"op": "remove_section", "section": "Studies"}]),
    );
    let staged: Vec<_> = call("proposals list", json!({}))
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["target_path"] == "profile/core.md")
        .cloned()
        .collect();
    assert_eq!(staged.len(), 1);
    assert!(
        !fs::read_to_string(vault.join("profile/core.md"))
            .unwrap()
            .contains("Japanese")
    );
    approve_all();
    let core = fs::read_to_string(vault.join("profile/core.md")).unwrap();
    assert!(
        core.contains("Takes an evening Japanese class.") && !core.contains("## Studies"),
        "{core}"
    );

    // Move a statement to a section of another note.
    call(
        "config set",
        json!({"key": "write_mode", "value": "direct"}),
    );
    let outline = call("outline read", json!({"path": "profile/core.md"}));
    let opening = &outline["groups"][0]["statements"];
    let index = opening
        .as_array()
        .unwrap()
        .iter()
        .position(|st| st["text"] == "Takes an evening Japanese class.")
        .unwrap();
    call(
        "outline move",
        json!({"path": "profile/core.md", "content": json!({
        "version": outline["version"], "section": null, "index": index,
        "to_path": "knowledge/lens.md", "to_section": "Learning"}).to_string()}),
    );
    assert!(
        !fs::read_to_string(vault.join("profile/core.md"))
            .unwrap()
            .contains("Japanese")
    );
    assert!(
        fs::read_to_string(vault.join("knowledge/lens.md"))
            .unwrap()
            .contains("## Learning\n\n- Takes an evening Japanese class.")
    );

    // Sub-branches and note branches form one memory map, which INDEX.md shows to AIs.
    organize(
        "gemini",
        json!([
            {"kind": "profile", "section": "education", "subsection": "MSc", "claim": "Starts a Master of Applied Oceanography in 2027."},
            {"kind": "project", "subject": "Reef survey", "branch": "academics / msc", "claim": "Reef survey maps coral cover."},
            {"kind": "person", "subject": "Leo", "branch": "Relationships / Family", "claim": "Leo is the owner's brother."},
        ]),
    );
    let core = fs::read_to_string(vault.join("profile/core.md")).unwrap();
    assert!(
        core.contains("### MSc\n\n- Starts a Master of Applied Oceanography in 2027."),
        "{core}"
    );
    let reef = fs::read_to_string(vault.join("projects/reef-survey.md")).unwrap();
    assert!(reef.contains("branch: Academics / Msc"), "{reef}");
    let index = fs::read_to_string(vault.join("INDEX.md")).unwrap();
    let map = index.split("## Notes").next().unwrap();
    assert!(map.contains("## Memory map"), "{index}");
    assert!(
        map.contains("  - MSc: `profile/core.md` § Academics › MSc (1)"),
        "{map}"
    );
    assert!(map.contains("`projects/reef-survey.md`"), "{map}");
    assert!(map.contains("- Relationships"), "{map}");
    assert!(
        map.contains("  - Family: `knowledge/people/leo.md`"),
        "{map}"
    );

    // The Atlas edits the map: rename a branch everywhere, and apply an organization.
    let rename = |path: Value, to: &str| {
        call(
            "map rename",
            json!({"content": json!({"path": path, "to": to}).to_string()}),
        )
    };
    rename(json!(["Academics", "MSc"]), "Masters");
    let core = fs::read_to_string(vault.join("profile/core.md")).unwrap();
    assert!(
        core.contains("### Masters") && !core.contains("### MSc"),
        "{core}"
    );
    assert!(
        fs::read_to_string(vault.join("projects/reef-survey.md"))
            .unwrap()
            .contains("branch: Academics / Masters")
    );
    rename(json!(["Projects"]), "Side projects");
    let garden = fs::read_to_string(vault.join("projects/garden-planner.md")).unwrap();
    assert!(
        garden.contains("branch: Side projects"),
        "default branches become explicit: {garden}"
    );
    let outline = call("outline read", json!({"path": "profile/core.md"}));
    let academics = outline["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["heading"] == "Academics")
        .unwrap()
        .clone();
    let studies = academics["statements"]
        .as_array()
        .unwrap()
        .iter()
        .position(|st| st["text"] == "Starts a Master of Applied Oceanography in 2027.")
        .unwrap();
    call(
        "map apply",
        json!({"content": json!({
        "versions": {"profile/core.md": outline["version"]},
        "statements": [{"path": "profile/core.md", "section": "Academics", "index": studies, "sub": "BSc"}],
        "notes": [{"path": "knowledge/lens.md", "branch": "Academics / BSc"}],
    }).to_string()}),
    );
    let map = call("map read", json!({}));
    let academics = map
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["name"] == "Academics")
        .unwrap();
    let bsc = academics["children"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["name"] == "BSc")
        .unwrap();
    assert_eq!(bsc["statements"][0]["count"], 1, "{bsc}");
    assert_eq!(bsc["notes"][0]["path"], "knowledge/lens.md", "{bsc}");
    let stale = run("map apply", &json!({"content": json!({
        "versions": {"profile/core.md": outline["version"]},
        "notes": [], "statements": [{"path": "profile/core.md", "section": "Academics", "index": 0, "sub": "X"}],
    }).to_string()})).unwrap();
    assert_eq!(stale["skipped"][0]["path"], "profile/core.md");

    // Readable titles for history entries and proposals live in Application Support.
    let commit = call("timeline list", json!({"limit": "1"}))[0]["commit"]
        .as_str()
        .unwrap()
        .to_owned();
    call(
        "titles set",
        json!({"key": format!("commit:{commit}"), "title": "Renamed MSc to Masters"}),
    );
    assert_eq!(
        call("timeline list", json!({"limit": "1"}))[0]["title"],
        "Renamed MSc to Masters"
    );
    assert!(run("titles set", &json!({"key": "notes:x", "title": "x"})).is_err());
    assert!(
        !fs::read_to_string(vault.join("INDEX.md"))
            .unwrap()
            .contains("Renamed MSc to Masters")
    );

    // Flat profile statements show as Unsorted, and map apply can move them into categories.
    fs::write(vault.join("profile/preferences.md"), "---\ntitle: Preferences\ntype: profile\n---\n# Preferences\n\n- Prefers metric units. _(chatgpt)_\n- Speaks Portuguese. _(chatgpt)_\n").unwrap();
    let map = call("map read", json!({}));
    let prefs = map
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["name"] == "Preferences")
        .unwrap();
    assert_eq!(prefs["statements"][0]["count"], 2, "{prefs}");
    let outline = call("outline read", json!({"path": "profile/preferences.md"}));
    call(
        "map apply",
        json!({"content": json!({
        "versions": {"profile/preferences.md": outline["version"]},
        "statements": [{"path": "profile/preferences.md", "section": null, "index": 0, "to_section": "formatting"}],
    }).to_string()}),
    );
    let prefs = fs::read_to_string(vault.join("profile/preferences.md")).unwrap();
    assert!(prefs.contains("# Preferences\n\n- Speaks Portuguese. _(chatgpt)_\n\n## Formatting\n\n- Prefers metric units."), "{prefs}");
    let facts = json!([{"kind":"profile","subject":"Profile","claim":"Does not use em dashes.","section":"writing","source_item":"No em dashes.","source_section":"Instructions"},
                        {"kind":"preference","subject":"Instructions","claim":"Uses Vim.","section":"tools"},
                        {"kind":"knowledge","subject":"Biology","claim":"Studies biology.","source_section":"Identity"},
                        {"kind":"journal","subject":"Porto","claim":"Frequently visits family in Porto.","date":"2025-05","source_section":"Identity"}]);
    let plan = call(
        "organize plan",
        json!({"content":json!({"facts": facts,"extracted":true}).to_string()}),
    );
    assert_eq!(
        plan["routes"],
        json!([
            "profile/preferences.md",
            "profile/core.md",
            "profile/core.md",
            "profile/core.md"
        ])
    );
    call(
        "notes write",
        json!({"path":"knowledge/category-only.md","content":"---\nbranch: Academics\n---\n# Category only"}),
    );
    let map = call("map read", json!({}));
    let note = map
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|node| node["notes"].as_array().unwrap())
        .find(|note| note["path"] == "knowledge/category-only.md")
        .unwrap();
    assert_eq!(note["placed"], false);
}
