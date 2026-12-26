mod asks;
mod computer;
mod linked;
mod mcp;
mod permission_hook;
mod wavr;
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::io::Read;
fn cli(args: Vec<String>) -> Result<Value> {
    let mut words = Vec::new();
    let mut fields = serde_json::Map::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => {}
            "--content-stdin" | "--override-content-stdin" => {
                let mut text = String::new();
                std::io::stdin().read_to_string(&mut text)?;
                // Windows shells and text-mode pipes send CRLF. Vault notes use LF, as on macOS.
                if cfg!(windows) {
                    text = text.replace("\r\n", "\n");
                }
                fields.insert("content".into(), text.into());
            }
            "--update-wikilinks" => {
                fields.insert("update_wikilinks".into(), true.into());
            }
            key if key.starts_with("--") => {
                fields.insert(
                    key[2..].replace('-', "_"),
                    args.next().context("Missing option value")?.into(),
                );
            }
            word => words.push(word.to_owned()),
        }
    }
    if words.is_empty() {
        bail!("Command required. Run editr-engine --help.")
    }
    editr_engine::commands::run(&words.join(" "), &fields.into())
}
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args == ["--help"] || args == ["-h"] {
        println!(
            "EditR — Markdown vault engine\nUsage: editr-engine <command> [options] --json\nCommands: writer context, code create|changes|review|publish|remove, plugins review|install|list|enable|disable|remove, jobs plan, projects index, route, chats handoff|usage|pin, questions parse, skills list|prepare, atlas links|create|link, dashboard, config get|set, recall, vault init|open|list|switch|move|move-memories, notes list|read|write|rename|delete, proposals list|diff|approve|reject, conflicts list|resolve, timeline list|show|preview|revert, briefing export, search, sync, upsert, audit, provenance, migrate, reorganize list|apply|revert|discard, mcp\nUse --path for a note, --id for a proposal, --content-stdin for Markdown, --key and --value for settings."
        );
        return;
    }
    // An AI app's permission hook. It writes only the app's hook answer to stdout.
    if args.first().map(String::as_str) == Some("permission-hook") {
        let app = args
            .iter()
            .skip_while(|a| *a != "--app")
            .nth(1)
            .cloned()
            .unwrap_or_default();
        permission_hook::run(&app);
        return;
    }
    // UsR's computer-use tools for one AI's turn in a chat; the app opens the port.
    if args == ["computer"] {
        if computer::serve().await.is_err() {
            eprintln!("EditR computer-use transport closed with an error.");
            std::process::exit(1)
        }
        return;
    }
    // `--chat` is the read-only server for an AI EditR runs in one of its chats.
    if args == ["mcp"] || args == ["mcp", "--chat"] {
        // An MCP host may persist stderr. Never log requests, replies or raw protocol errors.
        if mcp::serve(args.len() > 1).await.is_err() {
            eprintln!("EditR MCP transport closed with an error.");
            std::process::exit(1)
        }
        return;
    }
    match cli(args) {
        Ok(v) => println!("{}", json!({"ok":true,"data":v})),
        Err(e) => {
            println!("{}", json!({"ok":false,"error":format!("{e:#}")}));
            std::process::exit(1)
        }
    }
}
