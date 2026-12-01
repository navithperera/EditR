//! Bring an existing vault up to the current note format. It runs only when the owner asks,
//! and every change is staged as a proposal for review, in either write mode.
//!
//! Older notes still read as they are: one-date tags mean learned, and statements without a
//! tag simply have no provenance. What the migration changes is structure the protocol
//! requires but older imports did not keep:
//! - statements in a flat list at the top of `profile/core.md` or `profile/preferences.md`
//!   move under their category headings;
//! - an active project whose note says it finished is marked completed;
//! - statements written above a note's `# Title` line move below it.
use crate::note::{Doc, effective, pending, stage_as};
use anyhow::Result;
use editr_core::storage::{Store, today};
use serde_json::{Value, json};

pub const SOURCE: &str = "editr-migration";

/// Stage the migration's changes. Returns one entry per proposal.
pub fn run(s: &Store) -> Result<Value> {
    let waiting = pending(s)?;
    let paths: Vec<String> = {
        let db = s.db()?;
        let mut q = db.prepare("SELECT path FROM notes ORDER BY path")?;
        q.query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut staged = vec![];
    for path in paths {
        let before = effective(s, &path, &waiting)?;
        let Some(text) = &before.text else { continue };
        let mut doc = Doc::read(text)?;
        let mut changes = vec![];
        let lifted = crate::note::title_first(&mut doc);
        if lifted > 0 {
            changes.push(format!("move {lifted} statements below the title"));
        }
        let moved = crate::sections::file_loose(&mut doc, &path);
        if moved > 0 {
            changes.push(format!("file {moved} statements under category headings"));
        }
        if path.starts_with("projects/") && crate::status::recorded(&doc.meta) == "active" {
            let bullets = editr_core::statement::bullets(text);
            if let Some(e) = crate::status::infer(&doc.meta, &bullets, &today())
                && e.status == "completed"
            {
                doc.meta.insert("status".into(), "completed".into());
                changes.push(format!("mark completed: {}", e.because));
            }
        }
        if changes.is_empty() {
            continue;
        }
        let reason = format!("Upgrade note format: {}", changes.join("; "));
        let outcome = stage_as(s, &path, &before, &doc.render()?, SOURCE, &reason, true)?;
        staged.push(json!({"path": path, "changes": changes,
            "proposal_id": outcome.get("proposal_id")}));
    }
    s.sync(&format!("memory({SOURCE}): stage format upgrade"))?;
    Ok(json!({"staged": staged}))
}
