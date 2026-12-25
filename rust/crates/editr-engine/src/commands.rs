use anyhow::{Context, Result, bail, ensure};
use chrono::NaiveDate;
use editr_core::storage::{Store, atomic, heading_line, parse, render, stage_file, today};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs, path::Path};
use uuid::Uuid;
fn listing(s: &Store, kind: Option<&str>) -> Result<Vec<Value>> {
    let db = s.db()?;
    let mut q=db.prepare("SELECT path,title,note_type,updated,summary,tags FROM notes WHERE (?1 IS NULL OR note_type=?1) ORDER BY updated DESC,path")?;
    Ok(q.query_map([kind], note_row)?.collect::<Result<_, _>>()?)
}
fn note_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    Ok(
        json!({"path":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"type":r.get::<_,String>(2)?,
        "updated":r.get::<_,String>(3)?,"summary":r.get::<_,String>(4)?,"tags":r.get::<_,String>(5)?}),
    )
}
fn timeline(s: &Store, path: Option<&str>, limit: usize) -> Result<Value> {
    if !s.data()?.join("shadow.git/HEAD").exists() {
        return Ok(json!([]));
    }
    let count = format!("-n{}", limit.min(1000));
    let mut args = vec!["log", &count, "--format=%H%x1f%aI%x1f%s"];
    if let Some(p) = path {
        s.note_path(p)?;
        args.extend(["--", p]);
    }
    let o = s.git(&args)?;
    let db = s.db()?;
    Ok(json!(
        String::from_utf8(o.stdout)?
            .lines()
            .filter_map(|line| {
                let mut a = line.splitn(3, '\x1f');
                let commit = a.next()?;
                Some(
                    json!({"commit":commit,"timestamp":a.next()?,"message":a.next()?,
                    "title": title(&db, &format!("commit:{commit}"))}),
                )
            })
            .collect::<Vec<_>>()
    ))
}
/// The saved readable title for a history entry or proposal, if one was written.
fn title(db: &rusqlite::Connection, key: &str) -> Option<String> {
    db.query_row("SELECT title FROM titles WHERE key = ?", [key], |r| {
        r.get(0)
    })
    .ok()
}
/// Pending proposals for review, oldest first. Replaced proposals are left out. Each one lists
/// the other pending proposals that change the same note.
fn proposals(s: &Store) -> Result<Vec<Value>> {
    let mut result = all_proposals(s)?;
    result.retain(|p| p["superseded_by"].is_null());
    let targets: Vec<(String, String)> = result
        .iter()
        .map(|p| {
            (
                p["target_path"].as_str().unwrap_or_default().to_owned(),
                p["proposal_id"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect();
    for p in &mut result {
        let own = p["proposal_id"].as_str().unwrap_or_default().to_owned();
        let target = p["target_path"].as_str().unwrap_or_default().to_owned();
        p["same_target"] = json!(
            targets
                .iter()
                .filter(|(t, id)| *t == target && *id != own)
                .map(|(_, id)| id)
                .collect::<Vec<_>>()
        );
    }
    Ok(result)
}
fn all_proposals(s: &Store) -> Result<Vec<Value>> {
    let mut result = vec![];
    let db = s.db()?;
    let mut query = db.prepare(
        "SELECT path FROM file_state WHERE path GLOB '_inbox/proposals/*' ORDER BY path",
    )?;
    for row in query.query_map([], |row| row.get::<_, String>(0))? {
        let path = row?;
        // Another file left in the folder, or a damaged proposal: Check Up reports it.
        let Some((id, (proposal, _))) = Path::new(&path)
            .file_stem()
            .and_then(|v| v.to_str())
            .and_then(|v| v.parse::<Uuid>().ok())
            .and_then(|id| Some((id, s.proposal(id).ok()?)))
        else {
            continue;
        };
        let mut value = serde_json::to_value(proposal)?;
        value["title"] = json!(title(&db, &format!("proposal:{id}")));
        result.push(value);
    }
    Ok(result)
}
fn section(original: &str, heading: &str, content: &str) -> Result<String> {
    ensure!(
        !heading.trim().is_empty() && !heading.contains('\n'),
        "Invalid section title"
    );
    let (meta, body) = parse(original)?;
    let heading = heading.trim().trim_start_matches('#').trim();
    ensure!(!heading.is_empty(), "Invalid section title");
    let title = format!("## {heading}");
    let mut fence = None;
    let content = content
        .trim()
        .lines()
        .map(|line| {
            if heading_line(line, &mut fence).is_some() {
                format!(
                    "{}\\{}",
                    &line[..line.len() - line.trim_start().len()],
                    line.trim_start()
                )
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut fence = None;
    let mut out = String::new();
    let mut replacing = false;
    let mut found = false;
    for line in body.split_inclusive('\n') {
        let heading = heading_line(line, &mut fence);
        if heading == Some(&title) {
            ensure!(!found, "Ambiguous section");
            out.push_str(&format!("{title}\n{}\n\n", content.trim()));
            found = true;
            replacing = true;
            continue;
        }
        if heading.is_some() {
            replacing = false
        }
        if !replacing {
            out.push_str(line)
        }
    }
    if !found {
        out.push_str(&format!("\n{title}\n{}\n", content.trim()))
    }
    if meta.is_empty() {
        Ok(out)
    } else {
        render(&meta, &out)
    }
}
fn rename(s: &Store, from: &str, to: &str, links: bool) -> Result<Value> {
    let old = s.note_path(from)?;
    let new = s.note_path(to)?;
    ensure!(old.is_file(), "Source note missing");
    // Windows: a note's name must also be one a Mac can store, and a rename that only changes
    // capitals is allowed. The Mac keeps its single check below.
    #[cfg(windows)]
    let same_file = {
        ensure!(
            to.split('/').all(editr_core::paths::portable_name),
            "Names can't contain < > : \" | ? * or end in a dot or space, and can't be a device name such as CON, so the note opens on Windows and the Mac"
        );
        // A rename that only changes capitals names the same file on Windows and the Mac, whose file
        // systems ignore case: it is allowed, unless (on a system that keeps case) another note
        // really holds the new name.
        let case_only = from != to && from.to_lowercase() == to.to_lowercase();
        // The new name "exists" only through the old one when no entry in the folder has exactly
        // the new name.
        let same_file = case_only
            && new.try_exists()?
            && !fs::read_dir(new.parent().context("Vault path without a folder")?)?
                .filter_map(|e| e.ok())
                .any(|e| Some(e.file_name().as_os_str()) == new.file_name());
        // Two notes whose names differ only in capitals can't both live in a vault that opens on
        // Windows and the Mac.
        if !case_only {
            let lower = to.to_lowercase();
            if let Some(twin) = s
                .files()?
                .keys()
                .find(|k| k.as_str() != to && k.to_lowercase() == lower)
            {
                bail!(
                    "{twin} already exists; names that differ only in capitals are the same file on Windows and the Mac"
                );
            }
        }
        same_file
    };
    #[cfg(not(windows))]
    let same_file = false;
    ensure!(same_file || !new.try_exists()?, "Destination exists");
    let mut changes = vec![];
    if links {
        let targets = crate::atlas::Targets::load(s)?;
        let target = crate::atlas::link_key(to)?;
        for path in &targets.paths {
            let before = s.raw(path)?.context("Missing linked note")?;
            let after = targets.retarget(&before, from, target);
            if after != before {
                parse(&after)?;
                let dest = if path == from { to } else { path };
                let dest_path = s.note_path(dest)?;
                // Stage the replacement and rollback copy before changing any live filenames.
                let staged = stage_file(&dest_path, after.as_bytes(), s.mode(dest))?;
                let backup = stage_file(&dest_path, before.as_bytes(), s.mode(path))?;
                changes.push((dest.to_owned(), before, staged, backup));
            }
        }
    }
    fs::create_dir_all(new.parent().unwrap())?;
    fs::rename(&old, &new)?;
    let mut undo = vec![];
    let result = (|| {
        for (path, before, staged, backup) in changes {
            let dest = s.note_path(&path)?;
            ensure!(
                s.raw(&path)?.as_ref() == Some(&before),
                "Linked note changed: {path}"
            );
            staged.persist(&dest)?;
            undo.push((dest, backup));
        }
        s.sync(&format!("user: rename {from} to {to}"))
    })();
    if result.is_err() {
        for (dest, backup) in undo.into_iter().rev() {
            backup.persist(&dest).context("Rolling back link rewrite")?;
        }
        fs::rename(new, old).context("Rolling back rename")?;
    }
    result
}
/// One `## ` section of a note, heading included, matched like the organizer's headings.
fn section_text(raw: &str, name: &str) -> Result<String> {
    let (_, body) = parse(raw)?;
    let wanted = crate::note::heading(name);
    let mut out = String::new();
    let mut inside = false;
    let mut fence = None;
    for line in body.split_inclusive('\n') {
        if let Some(h) = heading_line(line, &mut fence) {
            if let Some(title) = h.strip_prefix("## ") {
                let title = title.trim();
                inside = title.eq_ignore_ascii_case(name.trim())
                    || crate::note::heading(title).eq_ignore_ascii_case(&wanted);
            } else if h.starts_with("# ") {
                inside = false;
            }
        }
        if inside {
            out.push_str(line);
        }
    }
    ensure!(!out.is_empty(), "No section named {name}");
    Ok(out)
}
/// Links between notes, without those touching a note the client can't see: such a link would
/// reveal that the note exists.
fn visible_links(s: &Store, access: &crate::access::Access) -> Result<Value> {
    let mut links = crate::atlas::links(s)?;
    if access.restricted()
        && let Value::Array(pairs) = &mut links
    {
        pairs.retain(|pair| {
            pair.as_array().is_some_and(|ends| {
                ends.iter()
                    .all(|end| end.as_str().is_some_and(|p| access.sees(p)))
            })
        });
    }
    Ok(links)
}

/// A note as a client may read it: filtered to its access level and shaped by its detail level.
fn read_note(
    s: &Store,
    access: &crate::access::Access,
    p: &str,
    section_name: Option<&str>,
    client: Option<&str>,
) -> Result<Value> {
    s.note_path(p)?;
    let raw = s.raw(p)?.context("Note missing")?;
    let raw = access.filter(p, &raw).context("Note missing")?;
    let detail = crate::detail::level(&s.config, client);
    // The source passages behind the statements this client can see, for full detail.
    let sources = || -> Result<Value> {
        let keys: BTreeSet<String> = raw.lines().map(editr_core::provenance::key).collect();
        let mut records = s.provenance(p)?;
        records.retain(|r| keys.contains(&r.key));
        Ok(json!(records))
    };
    if let Some(name) = section_name {
        let text = section_text(&raw, name)?;
        return Ok(match detail {
            "brief" => json!({"path": p, "section": name, "detail": detail,
                "text": crate::detail::brief(&text)}),
            "full" => json!({"path": p, "section": name, "detail": detail, "text": text,
                "sources": sources()?}),
            _ => json!({"path": p, "section": name, "text": text}),
        });
    }
    if detail == "brief" {
        return Ok(json!({"path": p, "detail": detail, "text": crate::detail::brief(&raw)}));
    }
    let (m, b) = parse(&raw)?;
    let stem = Path::new(p)
        .file_stem()
        .and_then(|x| x.to_str())
        .unwrap_or(p);
    let full = p.trim_end_matches(".md");
    let db = s.db()?;
    let mut query = db.prepare(
        "SELECT path,title,note_type,updated,summary,tags FROM notes
        WHERE path != ?1 AND path IN (SELECT source FROM note_links WHERE target IN (?2, ?3))
        ORDER BY updated DESC,path",
    )?;
    let backlinks = query
        .query_map([p, stem, full], note_row)?
        .collect::<Result<Vec<_>, _>>()?;
    let mut note = json!({"path":p,"raw":raw,"body":b,"frontmatter":m,"backlinks":backlinks});
    if detail == "full" {
        note["detail"] = json!(detail);
        note["sources"] = sources()?;
    }
    Ok(note)
}

pub fn run(cmd: &str, a: &Value) -> Result<Value> {
    if cmd.starts_with("plugins ") {
        return crate::plugins::run(&crate::support_directory()?.join("Plugins"), cmd, a);
    }
    if cmd == "jobs plan" {
        return crate::jobs::plan(a["content"].as_str().context("Missing jobs")?);
    }
    if cmd == "route" {
        return crate::route::choose(
            a["content"]
                .as_str()
                .context("Missing routing candidates")?,
        );
    }
    if cmd == "chats handoff" {
        return crate::turn::handoff(a["content"].as_str().context("Missing chat")?);
    }
    if cmd == "chats usage" {
        return Ok(crate::turn::usage(
            a["content"].as_str().unwrap_or(""),
            a["provider"].as_str().unwrap_or(""),
            a["model"].as_str().unwrap_or(""),
        ));
    }
    if cmd == "questions parse" {
        return Ok(crate::questions::parse(
            a["content"].as_str().context("Missing reply")?,
        ));
    }
    if matches!(cmd, "skills list" | "skills prepare") {
        return crate::skills::run(cmd, a);
    }
    let mut s = Store::open(crate::support_directory()?)?;
    let opt = |k: &str| a.get(k).and_then(Value::as_str);
    let req = |k: &str| opt(k).with_context(|| format!("Missing {k}"));
    if let Some(id) = opt("vault_id") {
        ensure!(
            Some(id.parse::<Uuid>()?) == s.config.active_vault_id,
            "Vault changed. Reopen the note."
        );
    }
    if cmd.starts_with("code ") {
        return crate::code::run(&s, cmd, a);
    }
    if matches!(cmd, "notes write" | "notes delete" | "timeline revert")
        && a.get("path").is_some()
        && let Some(base) = opt("base_sha256").or(opt("expected_state"))
    {
        let prior = s.raw(req("path")?)?;
        let actual = prior
            .map(|s| editr_core::storage::hash(s.as_bytes()))
            .unwrap_or_else(|| "absent".into());
        ensure!(
            actual == base,
            "The file changed since it was opened. Copy your edits before reloading."
        );
    }
    let limit = |key: &str, default: usize| -> Result<usize> {
        match a.get(key) {
            None => Ok(default),
            Some(v) => Ok(v
                .as_u64()
                .map(|n| n as usize)
                .or_else(|| v.as_str().and_then(|x| x.parse().ok()))
                .context("Invalid limit")?),
        }
    };
    let id = || -> Result<Uuid> { Ok(req("id")?.parse()?) };
    let path = || req("path");
    match cmd {
        "dashboard" if s.config.active_vault_id.is_none() => {
            return Ok(json!({
                "config":s.config,"notes":[],"proposals":[],"conflicts":[],"revisions":[]
            }));
        }
        "projects index" => {
            ensure!(opt("_client").is_none(), "Choose a project on the desktop");
            return crate::projects::index(
                &s,
                Path::new(path()?),
                opt("content").or_else(|| opt("query")).unwrap_or(""),
            );
        }
        "config get" => return Ok(serde_json::to_value(&s.config)?),
        // Before the sync every other command starts with, so a failing sync is reported, not fatal.
        "doctor" => return crate::doctor::run(&s),
        // Snapshots and restoring never need the memory folder synced first.
        "backup list" => return crate::backup::list(Path::new(req("folder")?)),
        "backup restore" => {
            return crate::backup::restore(Path::new(req("file")?), Path::new(req("dest")?));
        }
        "vault list" => return Ok(json!(s.config.vaults)),
        "vault init" | "vault open" => {
            let p = Path::new(path()?);
            if cmd == "vault open" {
                ensure!(p.is_dir(), "Folder missing")
            }
            return Ok(json!(
                s.init(
                    p,
                    opt("name")
                        .or_else(|| p.file_name()?.to_str())
                        .unwrap_or("Vault")
                )?
            ));
        }
        "vault switch" => {
            s.switch(id()?)?;
            return Ok(json!(s.vault()?));
        }
        "hooks status" | "hooks install" | "hooks remove" => {
            // The owner's home, or a test's stand-in.
            let home = std::env::var_os("EDITR_HOOKS_HOME")
                .map(std::path::PathBuf::from)
                .or_else(crate::home_directory)
                .context("Home folder unavailable")?;
            if cmd != "hooks status" {
                let app = req("app")?;
                ensure!(
                    crate::permissions::APPS.contains(&app),
                    "Choose claude, codex or antigravity"
                );
                if cmd == "hooks install" {
                    crate::permissions::install(&home, app, &std::env::current_exe()?)?;
                } else {
                    crate::permissions::remove(&home, app)?;
                }
            }
            return Ok(crate::permissions::status(&home));
        }
        "connect status" | "connect add" | "connect remove" => {
            // The owner's home, or a test's stand-in.
            let home = std::env::var_os("EDITR_HOOKS_HOME")
                .map(std::path::PathBuf::from)
                .or_else(crate::home_directory)
                .context("Home folder unavailable")?;
            let exe = std::env::current_exe()?;
            if cmd != "connect status" {
                let app = req("app")?;
                ensure!(
                    crate::connections::APPS.contains(&app),
                    "Choose claude, claude-desktop, codex or antigravity"
                );
                let cli = opt("cli").map(Path::new);
                if cmd == "connect add" {
                    crate::connections::add(&home, app, &exe, cli)?;
                } else {
                    crate::connections::remove(&home, app, cli)?;
                }
            }
            return Ok(crate::connections::status(&home, &exe));
        }
        "detail set" => {
            let client = crate::access::client_key(req("client")?);
            let level = req("level")?.trim().to_lowercase();
            ensure!(
                crate::detail::LEVELS.contains(&level.as_str()),
                "Choose brief, standard or full"
            );
            if client == "default" {
                s.config.default_detail = level;
            } else {
                s.config.detail.insert(client, level);
            }
            s.save()?;
            return Ok(json!({"default": s.config.default_detail, "clients": s.config.detail}));
        }
        "access set" | "access remove" => {
            let client = crate::access::client_key(req("client")?);
            if cmd == "access remove" {
                s.config.clients.remove(&client);
            } else {
                let level = req("level")?.trim().to_lowercase();
                ensure!(
                    editr_core::statement::LEVELS.contains(&level.as_str()),
                    "Choose normal, personal or private"
                );
                if client == "default" {
                    s.config.default_access = level;
                } else {
                    s.config.clients.insert(client, level);
                }
            }
            s.save()?;
            return Ok(json!({"default": s.config.default_access, "clients": s.config.clients}));
        }
        "config set" => {
            let k = req("key")?;
            let v = req("value")?;
            match k {
                "write_mode" => {
                    ensure!(matches!(v, "approval" | "direct"), "Invalid mode");
                    s.config.write_mode = v.into()
                }
                "shadow_git_enabled" => s.config.shadow_git_enabled = v.parse()?,
                "lock_memory_files" => s.config.lock_memory_files = v.parse()?,
                "enable_menu_bar_utility" => s.config.enable_menu_bar_utility = v.parse()?,
                "semantic_search" => s.config.semantic_search = v.parse()?,
                "permission_wait" => {
                    let secs: u64 = v.parse()?;
                    ensure!(
                        (15..=300).contains(&secs),
                        "Choose between 15 and 300 seconds"
                    );
                    s.config.permission_wait = secs
                }
                "explainer" => {
                    ensure!(
                        matches!(v, "apple" | "apps" | "wavr"),
                        "Choose apple, apps or wavr"
                    );
                    s.config.explainer = v.into()
                }
                _ => bail!("Unknown setting"),
            };
            if s.config.active_vault_id.is_some() {
                s.configure()?;
                s.sync("user: change settings")?;
            } else {
                s.save()?
            }
            return Ok(json!(s.config));
        }
        _ => {}
    }
    let synced = s.sync("external: sync vault changes")?;
    let access = match opt("_client") {
        None if cmd == "writer context" => crate::access::Access::writer(&s)?,
        Some(client) => crate::access::Access::capped(&mut s, client, opt("_cap"))?,
        None => crate::access::Access::owner(),
    };
    let result: Result<Value> = match cmd {
        "dashboard" => Ok(json!({"config":s.config, "notes":listing(&s, None)?,
            "links": if opt("include_links") == Some("true") { Some(crate::atlas::links(&s)?) } else { None },
            "sections": if opt("include_links") == Some("true") { Some(crate::atlas::sections(&s)?) } else { None },
            "proposals":proposals(&s)?, "conflicts":s.conflicts()?, "revisions":timeline(&s,None,100)?,
            "dumps":crate::organize::dumps(&s)?})),
        "atlas links" => visible_links(&s, &access),
        // Everything a phone's Home and Atlas show, in one run: the notes, the map, the links
        // between notes and their topic sections, filtered like each command alone.
        "snapshot" => Ok(json!({
            "notes": listing(&s, None)?,
            "map": crate::outline::map_read(&s)?,
            "links": visible_links(&s, &access)?,
            "sections": crate::atlas::sections(&s)?,
        })),
        "atlas sections" => crate::atlas::sections(&s),
        "atlas create" => {
            crate::atlas::create(&s, path()?, req("title")?, req("content")?, opt("parent"))
        }
        "atlas link" => crate::atlas::change_link(&s, path()?, opt("old"), opt("new")),
        "sync" => Ok(synced),
        "backup create" => crate::backup::create(&s, Path::new(req("folder")?), limit("keep", 14)?),
        "vault move-memories" => {
            s.relocate_memories(Path::new(req("dest")?))?;
            Ok(json!(s.vault()?))
        }
        "vault move" => {
            s.relocate(Path::new(req("dest")?))?;
            Ok(json!(s.vault()?))
        }
        "organizer context" => {
            let suggested = path()?;
            s.note_path(suggested)?;
            let hits = s.search(req("query")?, None, 2)?;
            let mut paths = std::collections::BTreeMap::new();
            paths.insert(suggested.to_owned(), String::new());
            for hit in hits {
                let path = hit["path"].as_str().context("Search path missing")?;
                let snippet = hit["snippet"].as_str().unwrap_or("");
                paths.insert(path.to_owned(), snippet.to_owned());
            }
            let mut notes = Vec::new();
            for (path, snippet) in paths {
                let raw = s.raw(&path)?;
                let excerpt = if let Some(raw) = &raw {
                    let (meta, body) = parse(raw)?;
                    let title = meta.get("title").and_then(|v| v.as_str());
                    if body.trim().is_empty()
                        || body
                            .trim()
                            .strip_prefix("# ")
                            .is_some_and(|h| Some(h) == title)
                    {
                        String::new()
                    } else if snippet.is_empty() {
                        body.chars().take(400).collect()
                    } else {
                        snippet
                    }
                } else {
                    String::new()
                };
                notes.push(json!({"path":path, "excerpt":excerpt, "raw":raw}));
            }
            Ok(json!(notes))
        }
        "note snapshot" => {
            let p = path()?;
            s.note_path(p)?;
            Ok(json!({"raw":s.raw(p)?}))
        }
        "notes list" => Ok(json!(listing(&s, opt("type"))?)),
        "notes create" => {
            let p = path()?;
            s.note_path(p)?;
            ensure!(s.raw(p)?.is_none(), "Note already exists");
            let t = req("title")?;
            let raw = editr_core::storage::new_note(p, t, &format!("# {t}\n"))?;
            s.user_write(p, Some(&raw), "user: create note")
        }
        "notes format" => {
            let (mut meta, body) = parse(req("content")?)?;
            let updates: serde_yaml::Mapping = serde_json::from_str(req("metadata_json")?)?;
            for (key, value) in updates {
                meta.insert(key, value);
            }
            Ok(json!({"raw":render(&meta,body)?}))
        }
        "notes read" => read_note(&s, &access, path()?, opt("section"), opt("_client")),
        // Many notes in one run, for a phone's offline copy. Notes the client can't see, or that
        // are gone, are left out rather than failing the batch.
        "notes read-many" => {
            let paths: Vec<String> = match a["paths"].as_str() {
                Some(text) => serde_json::from_str(text)?,
                None => serde_json::from_value(a["paths"].clone())?,
            };
            ensure!(paths.len() <= 200, "Read at most 200 notes at a time");
            Ok(json!(
                paths
                    .iter()
                    .filter_map(|p| read_note(&s, &access, p, None, opt("_client")).ok())
                    .collect::<Vec<_>>()
            ))
        }
        "notes write" => s.user_write(
            path()?,
            Some(req("content")?),
            opt("message").unwrap_or("user: save note"),
        ),
        "notes delete" => s.user_write(path()?, None, &format!("user: delete {}", path()?)),
        "notes rename" => {
            let from = req("from")?;
            let to = req("to")?;
            rename(&s, from, to, a["update_wikilinks"] == true)
        }
        "writer context" => {
            ensure!(opt("_client").is_none(), "Select memories on the desktop");
            let query = req("content")?;
            ensure!(query.len() <= 2048, "Shorten the memory query");
            Ok(json!(s.search_at(query, None, 3, 0)?))
        }
        "search" => Ok(json!(s.search_at(
            req("query")?,
            opt("type").or(opt("note_type")),
            limit("limit", 20)?,
            access.level,
        )?)),
        "upsert" | "delete_memory" => {
            let p = opt("target_path")
                .or(opt("path"))
                .context("Missing target path")?;
            s.note_path(p)?;
            access.check_write(p, s.raw(p)?.as_deref())?;
            let content = if cmd == "upsert" {
                let c = req("content")?;
                Some(if let Some(h) = opt("section") {
                    section(&s.raw(p)?.unwrap_or_default(), h, c)?
                } else if crate::sections::scheme(p).is_some() {
                    // Profile and preference statements always sit under a category heading.
                    let mut doc = crate::note::Doc::read(c)?;
                    if crate::sections::file_loose(&mut doc, p) > 0 {
                        doc.render()?
                    } else {
                        c.into()
                    }
                } else {
                    c.into()
                })
            } else {
                None
            };
            // An AI or phone can't save a password, key or card number; the owner still can.
            if let (Some(client), Some(new)) = (opt("_client"), content.as_deref()) {
                let old = s.raw(p)?.unwrap_or_default();
                let added: String = new
                    .lines()
                    .filter(|l| !old.lines().any(|o| o == *l))
                    .collect::<Vec<_>>()
                    .join("\n");
                let kinds = crate::secrets::find(&added);
                ensure!(
                    kinds.is_empty(),
                    "{client} tried to save what looks like {}. EditR doesn't keep secrets where connected AIs can read them; leave it out of the memory.",
                    kinds.join(" and ")
                );
            }
            let source = req("source_ai")?;
            if let Some(old) = opt("supersedes") {
                s.replaceable(old.parse()?, source)?;
            }
            // A paired phone's suggestions always wait for review, whatever the write mode.
            let outcome = if opt("review") == Some("true") {
                s.propose(
                    p,
                    content.as_deref(),
                    source,
                    req("reason")?,
                    opt("base_sha256"),
                )?
            } else {
                s.mutate(
                    p,
                    content.as_deref(),
                    source,
                    req("reason")?,
                    opt("base_sha256"),
                )?
            };
            if let Some(old) = opt("supersedes") {
                let new = outcome["proposal_id"]
                    .as_str()
                    .map(str::parse)
                    .transpose()?;
                s.supersede(old.parse()?, new, source)?;
                s.sync(&format!("memory({source}): replace proposal {old}"))?;
            }
            Ok(outcome)
        }
        "proposals pending" => {
            // What an agent needs to manage its proposals, without note contents.
            let now = chrono::Utc::now();
            Ok(json!(
                proposals(&s)?
                    .into_iter()
                    .filter(|p| p["target_path"].as_str().is_some_and(|t| s.note_path(t).is_ok()))
                    .map(|p| {
                        let created = chrono::DateTime::parse_from_rfc3339(
                            p["created_at"].as_str().unwrap_or_default(),
                        )
                        .ok();
                        let hours = created.map(|c| (now - c.with_timezone(&chrono::Utc)).num_hours());
                        json!({
                            "proposal_id": p["proposal_id"], "target_path": p["target_path"],
                            "action": p["action"], "source_ai": p["source_ai"],
                            "reason": p["reason"], "created_at": p["created_at"],
                            "age": hours.map(|h| if h < 48 { format!("{h} hours") } else { format!("{} days", h / 24) }),
                            "same_target": p["same_target"],
                        })
                    })
                    .collect::<Vec<_>>()
            ))
        }
        "proposals list" => Ok(json!(proposals(&s)?)),
        "proposals approve-all" => {
            // Oldest first, so later changes to the same note build on earlier ones. A proposal
            // whose note changed since it was made stays pending for a look.
            let mut pending = proposals(&s)?;
            pending.sort_by(|a, b| {
                a["created_at"]
                    .as_str()
                    .unwrap_or_default()
                    .cmp(b["created_at"].as_str().unwrap_or_default())
            });
            let mut approved = 0;
            let mut failed = vec![];
            for p in pending {
                let id: Uuid = p["proposal_id"].as_str().unwrap_or_default().parse()?;
                match s.review(id, true, None) {
                    Ok(_) => approved += 1,
                    Err(e) => failed
                        .push(json!({"proposal_id": id, "target_path": p["target_path"],
                        "error": format!("{e:#}")})),
                }
            }
            Ok(json!({"approved": approved, "failed": failed}))
        }
        "proposals diff" => s.diff(id()?),
        "proposals approve" | "proposals reject" => {
            s.review(id()?, cmd.ends_with("approve"), opt("content"))
        }
        "conflicts list" => Ok(json!(s.conflicts()?)),
        "conflicts resolve" => s.resolve_conflict(id()?, req("resolution")?, opt("content")),
        "conflicts add" => {
            Ok(json!({"id":s.add_conflict(req("target_path")?,req("content")?,req("source_ai")?)?}))
        }
        "audit" => {
            let cutoff = chrono::Local::now().date_naive() - chrono::Duration::days(30);
            let stale = listing(&s, Some("project"))?
                .into_iter()
                .filter(|v| {
                    NaiveDate::parse_from_str(v["updated"].as_str().unwrap_or(""), "%Y-%m-%d")
                        .is_ok_and(|d| d < cutoff)
                })
                .filter(|v| {
                    s.raw(v["path"].as_str().unwrap())
                        .ok()
                        .flatten()
                        .and_then(|b| Some(parse(&b).ok()?.0))
                        .is_some_and(|m| {
                            m.get("status").and_then(|v| v.as_str()).unwrap_or("active") == "active"
                        })
                })
                .collect::<Vec<_>>();
            let findings = crate::audit::findings(&s)?;
            let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
            for f in &findings {
                *counts
                    .entry(f["kind"].as_str().unwrap_or_default().to_owned())
                    .or_default() += 1;
            }
            let fix = a
                .get("stage_fixes")
                .or(a.get("fix"))
                .is_some_and(|v| v == true || v.as_str() == Some("true"));
            let staged = if fix {
                Some(crate::audit::stage_fixes(&s, &findings)?)
            } else {
                None
            };
            let status_contradictions: Vec<&Value> = findings
                .iter()
                .filter(|f| f["kind"] == "status_contradiction")
                .collect();
            Ok(
                json!({"proposals": proposals(&s)?.len(), "conflicts": synced["conflicts"],
                "stale_projects": stale, "counts": counts, "findings": findings,
                "status_contradictions": status_contradictions, "staged": staged}),
            )
        }
        "overview" => crate::overview::build(&s, &access),
        "briefing export" => {
            let folders =
                opt("folders").map(|s| s.split(',').map(str::trim).collect::<BTreeSet<_>>());
            let cap = limit("max_tokens", 2000)?.min(100000) * 4;
            let mut text = String::new();
            for n in listing(&s, None)? {
                let p = n["path"].as_str().unwrap();
                if folders
                    .as_ref()
                    .is_some_and(|v| !v.contains(p.split('/').next().unwrap()))
                {
                    continue;
                }
                let entry = format!("## {p}\n\n{}\n\n", s.raw(p)?.unwrap_or_default());
                let remaining = cap.saturating_sub(text.chars().count());
                if remaining == 0 {
                    break;
                }
                text.extend(entry.chars().take(remaining));
            }
            Ok(json!({"markdown":text,"estimated_tokens":text.chars().count().div_ceil(4)}))
        }
        "timeline list" => timeline(&s, opt("path"), limit("limit", 100)?),
        "timeline show" | "timeline preview" | "timeline revert" => {
            let rev = req("commit")?;
            ensure!(
                (7..=64).contains(&rev.len()) && rev.bytes().all(|b| b.is_ascii_hexdigit()),
                "Invalid revision"
            );
            let p = opt("path");
            if let Some(p) = p {
                s.note_path(p)?;
            }
            if cmd.ends_with("show") {
                let mut args = vec!["show", "--format=", "--no-ext-diff", rev];
                if let Some(p) = p {
                    args.extend(["--", p])
                }
                return Ok(json!({"diff":String::from_utf8_lossy(&s.git(&args)?.stdout)}));
            }
            let tree = String::from_utf8(s.git(&["ls-tree", "-rz", "--name-only", rev])?.stdout)?;
            let historical = tree
                .split('\0')
                .filter(|p| !p.is_empty() && s.note_path(p).is_ok())
                .collect::<BTreeSet<_>>();
            let trash: Vec<_> = if p.is_none() {
                listing(&s, None)?
                    .into_iter()
                    .filter_map(|n| {
                        let path = n["path"].as_str()?;
                        (!historical.contains(path)).then(|| path.to_owned())
                    })
                    .collect()
            } else {
                vec![]
            };
            let head = String::from_utf8(s.git(&["rev-parse", "HEAD"])?.stdout)?;
            let state = if let Some(p) = p {
                s.raw(p)?.map_or_else(
                    || "absent".into(),
                    |raw| editr_core::storage::hash(raw.as_bytes()),
                )
            } else {
                // Shadow history may be paused. Include the synced file contents in the guard.
                let db = s.db()?;
                let mut q = db.prepare("SELECT path,sha256 FROM file_state ORDER BY path")?;
                let state = q
                    .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                editr_core::storage::hash(&serde_json::to_vec(&(head.trim(), state))?)
            };
            if cmd == "timeline preview" {
                return Ok(json!({"trash":trash,"expected_state":state}));
            }
            if let Some(expected) = opt("expected_state").or(opt("base_sha256")) {
                ensure!(state == expected, "Vault changed since restore preview");
            }
            if let Some(p) = p {
                s.restore(rev, p)?
            } else {
                let mut restores = vec![];
                for p in &historical {
                    // A note that was unreadable then has no version to go back to: it stays
                    // as it is now.
                    let Some(raw) = String::from_utf8(s.historic(rev, p)?)
                        .ok()
                        .filter(|raw| parse(raw).is_ok())
                    else {
                        continue;
                    };
                    restores.push((*p, raw));
                }
                for (p, raw) in restores {
                    s.put(p, Some(&raw))?;
                }
                for p in &trash {
                    s.put(p, None)?;
                }
                s.sync(&format!("user: restore notes from {rev}"))?;
            }
            Ok(json!({"restored":rev, "trash":trash}))
        }
        "dump" => {
            let p = format!("_inbox/dumps/dump-{}-{}.md", today(), Uuid::new_v4());
            atomic(&s.resolve(&p, false)?, req("content")?.as_bytes(), 0o644)?;
            s.sync("user: save raw dump")?;
            Ok(json!({"path":p}))
        }
        "ignore get" => Ok(json!({"content":fs::read_to_string(s.resolve(".editrignore",true)?)?})),
        "ignore set" => {
            atomic(
                &s.resolve(".editrignore", true)?,
                req("content")?.as_bytes(),
                0o644,
            )?;
            s.sync("user: change exclusions")
        }
        "reconcile" => {
            // The command line passes facts as JSON text; MCP passes them as a list.
            let facts = match a["facts"].as_str() {
                Some(text) => serde_json::from_str(text)?,
                None => a["facts"].clone(),
            };
            let mut facts: Vec<crate::organize::Fact> = serde_json::from_value(facts)
                .context("facts must be a list of {topic or subject, claim} objects")?;
            crate::organize::conversation(&mut facts, opt("conversation"));
            if opt("review") == Some("true") {
                crate::organize::apply_for_review(&s, req("source_ai")?, facts)
            } else {
                crate::organize::apply(&s, req("source_ai")?, facts)
            }
        }
        "provenance" => {
            let p = path()?;
            let mut records = s.provenance(p)?;
            if access.restricted() {
                let raw = s.raw(p)?.unwrap_or_default();
                let visible = access.filter(p, &raw).context("Note missing")?;
                let keys: BTreeSet<String> =
                    visible.lines().map(editr_core::provenance::key).collect();
                records.retain(|r| keys.contains(&r.key));
            }
            Ok(json!({"path": p, "records": records}))
        }
        "migrate" => crate::migrate::run(&s),
        "chats list" | "chats read" if access.client.is_some() => {
            ensure!(
                access
                    .client
                    .as_deref()
                    .is_some_and(|id| id.starts_with("device:"))
                    && !access.restricted()
                    && opt("originals").is_none(),
                "Saved chats require private device access"
            );
            let mut result = crate::chats::run(&s, cmd, a)?;
            fn redact(chat: &mut Value) {
                if let Some(summary) = chat.as_object_mut() {
                    for key in ["path", "folders", "members"] {
                        summary.remove(key);
                    }
                }
            }
            if let Some(list) = result.as_array_mut() {
                list.iter_mut().for_each(redact);
            } else {
                redact(&mut result);
            }
            Ok(result)
        }
        "chats search" if access.client.is_some() => {
            ensure!(
                access
                    .client
                    .as_deref()
                    .is_some_and(|id| id.starts_with("device:")),
                "Chat search is not an AI tool"
            );
            // Chats have no per-line sensitivity. Only fully trusted devices can
            // search the archive. Other phones search their live chats only.
            if access.restricted() {
                Ok(json!([]))
            } else {
                crate::chats::run(&s, cmd, a)
            }
        }
        c if c.starts_with("chats ") => crate::chats::run(&s, c, a),
        c if c.starts_with("reorganize ") => crate::reorganize::run(&s, c, a),
        c if c.starts_with("transfer ") => crate::transfer::run(&s, c, a),
        "session save" => {
            let list = |key: &str| -> Vec<String> {
                match a.get(key) {
                    Some(Value::Array(items)) => items
                        .iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect(),
                    Some(Value::String(one)) => vec![one.clone()],
                    _ => vec![],
                }
            };
            crate::organize::save_session(
                &s,
                req("source_ai")?,
                &list("summary"),
                &list("topics"),
                opt("date"),
                opt("conversation"),
            )
        }
        "confirm" => {
            let details: Vec<String> = match a.get("details") {
                Some(Value::Array(items)) => items
                    .iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect(),
                Some(Value::String(one)) => vec![one.clone()],
                _ => vec![],
            };
            crate::confirm::confirm(
                &s,
                &access,
                crate::confirm::Confirmation {
                    path: path()?,
                    statement: req("statement")?,
                    text: opt("text"),
                    details,
                    via: req("source_ai")?,
                },
            )
        }
        // Which lines of a text hold a secret, so the app can leave them out before any AI
        // reads the text.
        "secrets check" => {
            let lines: Vec<Value> = req("content")?
                .split('\n')
                .enumerate()
                .filter_map(|(i, line)| {
                    let kinds = crate::secrets::find(line);
                    (!kinds.is_empty()).then(|| json!({"line": i, "kinds": kinds}))
                })
                .collect();
            Ok(json!({ "lines": lines }))
        }
        "organize plan" | "organize apply" => {
            let input: Value =
                serde_json::from_str(req("content")?).context("Organizer input must be JSON")?;
            let mut facts: Vec<crate::organize::Fact> =
                serde_json::from_value(input["facts"].clone()).context("Missing facts")?;
            crate::organize::conversation(&mut facts, input["conversation"].as_str());
            if input["extracted"] == true {
                facts
                    .iter_mut()
                    .for_each(crate::organize::classify_extracted);
            }
            if cmd == "organize plan" {
                crate::organize::plan(&s, &facts)
            } else {
                let source = input["source_ai"].as_str().context("Missing source_ai")?;
                crate::organize::apply(&s, source, facts)
            }
        }
        "outline read" => crate::outline::read(&s, path()?),
        "map read" => crate::outline::map_read(&s),
        "map rename" | "map apply" => {
            let input: Value =
                serde_json::from_str(req("content")?).context("Map input must be JSON")?;
            if cmd == "map rename" {
                crate::outline::map_rename(&s, &input)
            } else {
                crate::outline::map_apply(&s, &input)
            }
        }
        "outline edit" | "outline move" => {
            let input: Value =
                serde_json::from_str(req("content")?).context("Outline input must be JSON")?;
            if cmd == "outline edit" {
                crate::outline::edit(&s, path()?, &input)
            } else {
                crate::outline::transfer(&s, path()?, &input)
            }
        }
        "titles set" => {
            let key = req("key")?;
            let text = req("title")?.trim();
            ensure!(
                key.starts_with("commit:") || key.starts_with("proposal:"),
                "Titles describe history entries or proposals"
            );
            ensure!(
                !text.is_empty() && text.chars().count() <= 120 && !text.contains(['\n', '\r']),
                "Use a single-line title of up to 120 characters"
            );
            s.db()?.execute(
                "INSERT OR REPLACE INTO titles(key, title) VALUES (?, ?)",
                rusqlite::params![key, text],
            )?;
            Ok(json!({"key": key, "title": text}))
        }
        "dumps list" => crate::organize::dumps(&s),
        "dumps read" => crate::organize::read_dump(&s, path()?),
        "dumps archive" => crate::organize::archive_dump(&s, path()?),
        "access list" => Ok(
            json!({"default": s.config.default_access, "clients": s.config.clients,
            "default_detail": s.config.default_detail, "detail": s.config.detail}),
        ),
        _ => bail!("Unknown command: {cmd}"),
    };
    let mut value = result?;
    access.redact(&mut value);
    Ok(value)
}
