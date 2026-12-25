use editr_core::{
    platform,
    storage::{Store, parse},
};
use std::{fs, path::Path};
use tempfile::TempDir;
use uuid::Uuid;
/// A link inside the vault to a folder outside it: a symlink where the system allows one, else
/// (Windows without Developer Mode) a directory junction.
fn link_outside(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    if std::os::windows::fs::symlink_dir(target, link).is_err() {
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .status()
            .unwrap();
        assert!(status.success(), "mklink /J failed");
    }
}
fn setup() -> (TempDir, Store) {
    let t = TempDir::new().unwrap();
    let mut s = Store::open(t.path().join("support")).unwrap();
    s.init(&t.path().join("vault"), "Personal").unwrap();
    (t, s)
}
#[test]
fn scaffold_incremental_search_and_privacy() {
    let (_t, s) = setup();
    let root = s.root().unwrap();
    assert!(root.join("AGENTS.md").is_file());
    assert!(!root.join(".git").exists());
    assert!(s.data().unwrap().join("index.sqlite").exists());
    assert_eq!(s.sync("sync").unwrap()["changed"], 0);
    s.user_write(
        "knowledge/prism.md",
        Some("# Prism\nOptical dispersion"),
        "user: optics",
    )
    .unwrap();
    assert_eq!(
        s.search("dispersion", None, 10).unwrap()[0]["path"],
        "knowledge/prism.md"
    );
    fs::write(root.join(".editrignore"), "knowledge/prism.md\n").unwrap();
    s.sync("sync").unwrap();
    assert!(s.search("dispersion", None, 10).unwrap().is_empty());
    assert!(s.raw("knowledge/prism.md").is_err());
    assert!(
        !fs::read_to_string(root.join("INDEX.md"))
            .unwrap()
            .contains("prism")
    );
    link_outside(&std::env::temp_dir(), &root.join("escape"));
    assert!(s.raw("escape/example.md").is_err());
    assert!(s.raw("../foo").is_err());
}
#[test]
fn approve_and_preserve_metadata_then_reject_stale() {
    let (_t, mut s) = setup();
    let path = "projects/lens.md";
    let p = s
        .mutate(
            path,
            Some("---\ncustom: 17\n---\n# Lens\n"),
            "test",
            "lens",
            None,
        )
        .unwrap();
    let id = Uuid::parse_str(p["proposal_id"].as_str().unwrap()).unwrap();
    assert!(s.raw(path).unwrap().is_none());
    assert!(!s.diff(id).unwrap()["hunks"].as_array().unwrap().is_empty());
    s.review(id, true, None).unwrap();
    let p = s
        .mutate(path, Some("revised"), "test", "correction", None)
        .unwrap();
    let id = Uuid::parse_str(p["proposal_id"].as_str().unwrap()).unwrap();
    s.config.write_mode = "direct".into();
    s.config.lock_memory_files = true;
    s.configure().unwrap();
    s.mutate(path, Some("new state"), "test", "change", None)
        .unwrap();
    assert!(s.review(id, true, None).is_err());
    s.review(id, false, None).unwrap();
    let raw = s.raw(path).unwrap().unwrap();
    assert_eq!(parse(&raw).unwrap().0["custom"].as_i64(), Some(17));
    assert_eq!(
        platform::mode(&s.resolve(path, false).unwrap().metadata().unwrap()),
        0o444
    );
    assert!(
        s.raw("AGENTS.md")
            .unwrap()
            .unwrap()
            .contains("**Direct Edits**")
    );
}
#[test]
fn history_deletion_recovery_and_conflicts() {
    let (_t, s) = setup();
    let p = "knowledge/k.md";
    s.user_write(p, Some("first"), "user: first").unwrap();
    let rev = String::from_utf8(s.git(&["rev-parse", "HEAD"]).unwrap().stdout).unwrap();
    s.user_write(p, Some("second"), "user: second").unwrap();
    s.restore(rev.trim(), p).unwrap();
    assert_eq!(s.raw(p).unwrap().as_deref(), Some("first"));
    // External deletion also exercises providers which deliver a delete event.
    fs::remove_file(s.resolve(p, false).unwrap()).unwrap();
    s.sync("external: sync vault changes").unwrap();
    assert!(s.raw(p).unwrap().is_none());
    s.restore(rev.trim(), p).unwrap();
    let id = s.add_conflict(p, "different", "external").unwrap();
    assert_eq!(s.conflicts().unwrap().len(), 1);
    s.resolve_conflict(id, "custom", Some("merged")).unwrap();
    assert!(s.conflicts().unwrap().is_empty());
    assert_eq!(s.raw(p).unwrap().as_deref(), Some("merged"));
}
#[test]
fn history_waits_for_disk_space_and_catches_up() {
    let (_t, mut s) = setup();
    let count = |s: &Store| {
        String::from_utf8(s.git(&["rev-list", "--count", "HEAD"]).unwrap().stdout)
            .unwrap()
            .trim()
            .to_owned()
    };
    let before = count(&s);
    // Too little room for history: the memory is still saved and found, but history waits.
    s.history_reserve = u64::MAX;
    let note = s.root().unwrap().join("knowledge/tide.md");
    fs::write(&note, "# Tide\nSpring tides follow the full moon\n").unwrap();
    let result = s.sync("external: tide").unwrap();
    assert!(result["history_waiting"].as_u64().unwrap() > 0);
    assert_eq!(count(&s), before);
    assert_eq!(
        s.search("spring tides", None, 10).unwrap()[0]["path"],
        "knowledge/tide.md"
    );
    // Once there's room, the waiting change goes into history with no new edit.
    s.history_reserve = 0;
    let result = s.sync("sync").unwrap();
    assert!(result.get("history_waiting").is_none());
    assert_ne!(count(&s), before);
    assert!(
        !s.git(&["ls-files", "--", "knowledge/tide.md"])
            .unwrap()
            .stdout
            .is_empty()
    );
}
#[test]
fn move_preserves_association_and_verifies_private_files() {
    let (t, mut s) = setup();
    let id = s.vault().unwrap().id;
    let data = s.data().unwrap();
    fs::write(s.root().unwrap().join(".private"), b"private").unwrap();
    let dest = t.path().join("Google Drive").join("Brain");
    fs::create_dir(dest.parent().unwrap()).unwrap();
    s.config.lock_memory_files = true;
    s.configure().unwrap();
    s.relocate(&dest).unwrap();
    assert_eq!(s.vault().unwrap().id, id);
    assert_eq!(s.data().unwrap(), data);
    assert!(!s.config.lock_memory_files);
    assert!(s.vault().unwrap().is_cloud_synced);
    assert_eq!(fs::read(dest.join(".private")).unwrap(), b"private");
}

#[test]
fn migrates_backlinks_and_preserves_history_of_removed_files() {
    let (_dir, s) = setup();
    let root = s.root().unwrap();
    let unusual = "knowledge/-[café] entry.md";
    let removed = "knowledge/removed.md";
    fs::write(
        root.join(unusual),
        "# Entry\n[[goal|alias]] [[goal#section]]",
    )
    .unwrap();
    fs::write(root.join(removed), "# Removed\n[[goal]]").unwrap();
    s.sync("baseline").unwrap();
    // A released v0 index has notes and FTS data, but no link table.
    let db = s.db().unwrap();
    db.execute_batch("DROP TABLE note_links; PRAGMA user_version=0;")
        .unwrap();
    drop(db);
    fs::remove_file(root.join(removed)).unwrap();
    s.sync("migrate and sync").unwrap();
    let links = || {
        s.db()
            .unwrap()
            .prepare("SELECT source FROM note_links WHERE target='goal'")
            .unwrap()
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
    };
    assert_eq!(links(), vec![unusual]);
    assert!(
        s.git(&["ls-files", "--", removed])
            .unwrap()
            .stdout
            .is_empty()
    );
    assert_eq!(s.sync("unchanged").unwrap()["changed"], 0);
    fs::write(root.join(unusual), "# Entry\n[[other]]").unwrap();
    s.sync("update").unwrap();
    assert!(links().is_empty());
    fs::write(root.join(unusual), "[[goal]]").unwrap();
    s.sync("restore link").unwrap();
    fs::write(root.join(".editrignore"), "knowledge/\n").unwrap();
    s.sync("exclude").unwrap();
    assert!(links().is_empty());
}

#[test]
fn move_memories_copies_only_memories_and_keeps_history() {
    let (t, mut s) = setup();
    let id = s.vault().unwrap().id;
    let data = s.data().unwrap();
    let old = s.root().unwrap().to_owned();
    s.user_write(
        "knowledge/lens.md",
        Some("# Lens\nFocuses light"),
        "user: lens",
    )
    .unwrap();
    // Project files and an embedded repository at the root are not memories.
    fs::write(old.join("README.md"), "# App readme").unwrap();
    fs::create_dir_all(old.join("build/profile")).unwrap();
    fs::write(old.join("build/profile/artifact.md"), "# Artifact").unwrap();
    fs::create_dir(old.join(".git")).unwrap();
    fs::write(old.join("_inbox/dumps/raw.md"), "raw capture").unwrap();
    fs::remove_dir(old.join("journal")).unwrap();
    let before = String::from_utf8(s.git(&["log", "--format=%H"]).unwrap().stdout).unwrap();
    let originals: Vec<_> = [
        "knowledge/lens.md",
        "profile/core.md",
        "AGENTS.md",
        ".editrignore",
    ]
    .iter()
    .map(|p| (p.to_string(), fs::read(old.join(p)).unwrap()))
    .collect();

    // Non-empty and overlapping destinations are refused before anything is copied.
    let occupied = t.path().join("occupied");
    fs::create_dir(&occupied).unwrap();
    fs::write(occupied.join("x"), "x").unwrap();
    assert!(s.relocate_memories(&occupied).is_err());
    assert!(s.relocate_memories(&old.join("inside")).is_err());
    assert_eq!(s.root().unwrap(), old);

    let dest = t.path().join("Memories");
    fs::create_dir(&dest).unwrap();
    s.relocate_memories(&dest).unwrap();
    let dest = editr_core::platform::canonicalize(&dest).unwrap();
    assert_eq!(s.root().unwrap(), dest);
    assert_eq!(s.vault().unwrap().id, id);
    assert_eq!(s.data().unwrap(), data);
    for dir in [
        "profile",
        "projects",
        "knowledge",
        "journal",
        "_inbox/proposals",
        "_inbox/dumps",
    ] {
        assert!(dest.join(dir).is_dir(), "{dir}");
    }
    for (p, bytes) in &originals {
        assert_eq!(&fs::read(old.join(p)).unwrap(), bytes, "original {p}");
        if p != "AGENTS.md" {
            assert_eq!(&fs::read(dest.join(p)).unwrap(), bytes, "copy {p}");
        }
    }
    assert_eq!(
        fs::read(dest.join("_inbox/dumps/raw.md")).unwrap(),
        b"raw capture"
    );
    assert!(dest.join("INDEX.md").is_file());
    for absent in ["README.md", "build", ".git"] {
        assert!(!dest.join(absent).exists(), "{absent}");
    }
    let mut entries: Vec<_> = fs::read_dir(&dest)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    entries.sort();
    assert_eq!(
        entries,
        [
            ".editrignore",
            "AGENTS.md",
            "INDEX.md",
            "_inbox",
            "journal",
            "knowledge",
            "profile",
            "projects"
        ]
    );
    // Shadow history continues in Application Support, never in the vault.
    let after = String::from_utf8(s.git(&["log", "--format=%H"]).unwrap().stdout).unwrap();
    assert!(after.ends_with(&before));
    assert_eq!(
        s.search("focuses", None, 5).unwrap()[0]["path"],
        "knowledge/lens.md"
    );
    assert!(
        s.git(&["ls-files", "--", "README.md"])
            .unwrap()
            .stdout
            .is_empty()
    );
}

#[test]
fn history_section_is_reused() {
    use editr_core::storage::with_history;
    let first = with_history("New claim", "# Topic\n\nOld claim\n", "2026-01-01");
    assert_eq!(
        first,
        "# Topic\n\nNew claim\n\n## History\n\n2026-01-01 — Old claim\n"
    );
    let second = with_history("Newest claim", &first, "2026-02-01");
    assert_eq!(second.matches("## History").count(), 1);
    let newest = second.find("2026-02-01 — New claim").unwrap();
    let oldest = second.find("2026-01-01 — Old claim").unwrap();
    assert!(newest < oldest, "{second}");
}

#[test]
fn upgrades_an_unedited_protocol_only() {
    let (_t, s) = setup();
    let agents = s.root().unwrap().join("AGENTS.md");
    fs::write(&agents, editr_core::PREVIOUS_PROTOCOLS[0]).unwrap();
    s.configure().unwrap();
    let text = fs::read_to_string(&agents).unwrap();
    assert!(text.contains("knowledge/people/") && text.contains("**Approval Queue**"));
    // A plain sync upgrades it too, so existing vaults pick up the new protocol.
    fs::write(&agents, editr_core::PREVIOUS_PROTOCOLS[0]).unwrap();
    s.sync("sync").unwrap();
    assert!(
        fs::read_to_string(&agents)
            .unwrap()
            .contains("knowledge/people/")
    );
    // Every earlier shipped protocol upgrades to the current one, which describes the memory map.
    for previous in editr_core::PREVIOUS_PROTOCOLS {
        fs::write(&agents, previous).unwrap();
        s.sync("sync").unwrap();
        assert!(
            fs::read_to_string(&agents)
                .unwrap()
                .contains("memory map at the top of `INDEX.md`")
        );
    }
    let custom = format!("{}\nMy own rule.\n", editr_core::PREVIOUS_PROTOCOLS[0]);
    fs::write(&agents, &custom).unwrap();
    s.configure().unwrap();
    assert!(
        fs::read_to_string(&agents)
            .unwrap()
            .contains("My own rule.")
    );
}

#[test]
fn indexes_topic_sections() {
    let (_t, s) = setup();
    let root = s.root().unwrap();
    fs::write(
        root.join("profile/core.md"),
        "# Core profile\n\n## Identity\n\n- Lives in Porto.\n- Speaks Portuguese.\n\n## Family & relationships\n\n- Has a brother.\n\n## History\n\n- Until 2025: old\n",
    )
    .unwrap();
    s.sync("sections").unwrap();
    let rows: Vec<(String, i64)> = s
        .db()
        .unwrap()
        .prepare("SELECT heading, statements FROM note_sections WHERE path='profile/core.md' ORDER BY ord")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        rows,
        [
            ("Identity".to_owned(), 2),
            ("Family & relationships".to_owned(), 1)
        ]
    );
    let index = fs::read_to_string(root.join("INDEX.md")).unwrap();
    assert!(
        index.contains("| sections: Identity, Family & relationships"),
        "{index}"
    );
    fs::remove_file(root.join("profile/core.md")).unwrap();
    s.sync("removed").unwrap();
    let left: i64 = s
        .db()
        .unwrap()
        .query_row("SELECT count(*) FROM note_sections", [], |r| r.get(0))
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn version_four_without_titles_gains_the_table() {
    // A pre-release 0.4.0 left some indexes at version 4 without the titles table.
    let (_t, s) = setup();
    s.db()
        .unwrap()
        .execute_batch("DROP TABLE titles; PRAGMA user_version = 4;")
        .unwrap();
    let db = s.db().unwrap();
    let version: i64 = db
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 6);
    db.execute(
        "INSERT INTO titles(key, title) VALUES ('commit:x', 'y')",
        [],
    )
    .unwrap();
}

#[test]
fn today_is_the_local_calendar_date() {
    assert_eq!(
        editr_core::storage::today(),
        chrono::Local::now().date_naive().to_string()
    );
}

#[test]
fn review_finishes_an_already_applied_proposal() {
    let (_t, s) = setup();
    let path = "knowledge/partial.md";
    let proposal = s
        .mutate(path, Some("# Created"), "test", "create", None)
        .unwrap();
    let id = Uuid::parse_str(proposal["proposal_id"].as_str().unwrap()).unwrap();
    let (_, desired) = s.proposal(id).unwrap();
    s.put(path, Some(&desired)).unwrap();
    s.review(id, true, None).unwrap();
    assert!(s.proposal(id).is_err());
    let deletion = s.mutate(path, None, "test", "remove", None).unwrap();
    let id = Uuid::parse_str(deletion["proposal_id"].as_str().unwrap()).unwrap();
    fs::remove_file(s.note_path(path).unwrap()).unwrap();
    s.review(id, true, None).unwrap();
    assert!(s.proposal(id).is_err());
}

#[test]
fn version_five_indexes_statements_on_upgrade() {
    let (_t, s) = setup();
    s.user_write(
        "knowledge/optics.md",
        Some(
            "---\ntitle: Optics\n---\n# Optics\n\n## Prisms\n\n- A prism splits light. _(user)_\n",
        ),
        "test",
    )
    .unwrap();
    s.db()
        .unwrap()
        .execute_batch("DELETE FROM statements; PRAGMA user_version = 5;")
        .unwrap();
    s.sync("upgrade").unwrap();
    let hits = s.search("prism", None, 5).unwrap();
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0]["heading"], "Prisms");
    assert_eq!(hits[0]["line"], 8);
    assert_eq!(hits[0]["text"], "A prism splits light.");
}

#[test]
fn an_index_from_an_earlier_version_rereads_sensitivity() {
    let (_t, s) = setup();
    s.user_write(
        "knowledge/optics.md",
        Some("\u{feff}---\ntitle: Optics\nsensitivity: private\n---\n# Optics\n\n- A prism splits light.\n"),
        "test",
    )
    .unwrap();
    // As 0.7.1 indexed it.
    s.db()
        .unwrap()
        .execute_batch("UPDATE statements SET level = 0; DROP TABLE unreadable;")
        .unwrap();
    s.sync("upgrade").unwrap();
    assert!(s.search_at("prism", None, 5, 1).unwrap().is_empty());
    assert_eq!(s.search_at("prism", None, 5, 2).unwrap().len(), 1);
}
