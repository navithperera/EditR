//! A chat starts as ordinary Markdown. Later revisions keep a prefix of one
//! branch and append just the new suffix. Ignore an interrupted final append.
use anyhow::{Context, Result, ensure};
use rusqlite::{Transaction, params};
use serde_json::Value;
use std::collections::BTreeMap;
pub const MARK: &str = "<!-- wavr ";
pub const REV: &str = "\n<!-- editr-revision ";
pub const END: &str = "\n<!-- editr-end -->";
pub struct Log<'a> {
    pub meta: Value,
    pub active: String,
    pub pins: BTreeMap<String, Value>,
    pub branches: BTreeMap<String, Vec<&'a str>>,
    /// Branch keys, oldest first, so a branch keeps its number.
    pub order: Vec<String>,
}
fn blocks(s: &str) -> impl Iterator<Item = &str> {
    s.split(MARK).skip(1).map(|b| b.trim_end_matches('\n'))
}
impl<'a> Log<'a> {
    pub fn read(raw: &'a str) -> Result<Self> {
        let (yaml, body) = crate::storage::parse(raw)?;
        let mut meta = serde_json::to_value(yaml)?;
        let mut parts = body.split(REV);
        let mut active = meta["branch"].as_str().unwrap_or("main").to_owned();
        let mut pins = BTreeMap::from([(active.clone(), meta["pins"].clone())]);
        let mut branches = BTreeMap::from([(
            active.clone(),
            blocks(parts.next().unwrap_or_default()).collect::<Vec<_>>(),
        )]);
        let mut order = vec![active.clone()];
        for part in parts {
            let Some((whole, _)) = part.split_once(END) else {
                continue;
            };
            let (head, body) = whole.split_once(" -->\n").context("Broken chat revision")?;
            let delta: Value = serde_json::from_str(head)?;
            let base = delta["base"].as_str().context("Missing parent")?;
            let count = delta["keep"].as_u64().context("Missing prefix")? as usize;
            let next = &delta["meta"];
            ensure!(next["id"] == meta["id"], "Chat ID changed");
            active = next["branch"].as_str().unwrap_or("main").to_owned();
            if base != active {
                ensure!(
                    branches.len() < 128 || branches.contains_key(&active),
                    "Too many chat branches"
                );
                let fork = branches
                    .get(base)
                    .context("Unknown branch")?
                    .get(..count)
                    .context("Missing messages")?
                    .to_vec();
                if branches.insert(active.clone(), fork).is_none() {
                    order.push(active.clone());
                }
            }
            let chain = branches.get_mut(&active).context("Unknown branch")?;
            ensure!(count <= chain.len(), "Missing messages");
            chain.truncate(count);
            chain.extend(blocks(body));
            pins.insert(active.clone(), next["pins"].clone());
            meta = next.clone();
        }
        Ok(Self {
            meta,
            pins,
            active,
            branches,
            order,
        })
    }
}

pub fn setup(tx: &Transaction<'_>) -> Result<()> {
    // Keep the vault readable by 0.7 clients. Backfill existing chats once.
    if !tx.table_exists(None, "chat_search")? {
        tx.execute_batch("CREATE VIRTUAL TABLE chat_search USING fts5(path UNINDEXED,chat UNINDEXED,post UNINDEXED,date UNINDEXED,title,sender,message);
 DELETE FROM file_state WHERE path GLOB '_chats/*.md';")?;
    }
    Ok(())
}
pub fn index(tx: &Transaction<'_>, path: &str, raw: &str) -> Result<()> {
    tx.execute("DELETE FROM chat_search WHERE path=?", [path])?;
    let Ok(log) = Log::read(raw) else {
        return Ok(());
    };
    let (Some(chat), Some(title)) = (log.meta["id"].as_str(), log.meta["title"].as_str()) else {
        return Ok(());
    };
    let mut insert = tx.prepare_cached(
        "INSERT INTO chat_search(path,chat,post,date,title,sender,message) VALUES(?,?,?,?,?,?,?)",
    )?;
    for block in &log.branches[&log.active] {
        let Some((head, body)) = block.split_once(" -->") else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<Value>(head) else {
            continue;
        };
        let (Some(id), Some(sender), Some(date)) =
            (v["id"].as_i64(), v["sender"].as_str(), v["date"].as_str())
        else {
            continue;
        };
        let msg = body
            .trim_start_matches('\n')
            .split_once('\n')
            .map(|(_, s)| s.trim())
            .unwrap_or("");
        insert.execute(params![path, chat, id, date, title, sender, msg])?;
    }
    Ok(())
}
