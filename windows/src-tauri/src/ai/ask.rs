//! Ask connected AIs, as the Mac's `AskForMemories`: AIs invited into a chat compare what they
//! know about the owner with the whole Memory Atlas, and send what's new or changed through
//! `reconcile_memory_dump`. The request is a post in the chat other features use.
use super::app::Chats;
use super::room::OWNER;
use serde_json::{Value, json};
use tauri::State;

/// The chat message for the chosen AIs.
pub fn message(names: &[String], focus: &str) -> String {
    let mentions: Vec<String> = names.iter().map(|n| format!("@{n}")).collect();
    let focus = focus.trim();
    let mut text = format!(
        "{} Please compare what you know about me with my whole EditR Memory Atlas, then add what's missing and correct what's out of date.\n\
1. Call get_brain_overview to see what's saved. Use search_memory or read_note to check anything you're unsure of.\n\
2. Gather what you know about me: your saved memories, custom instructions and our conversations. Leave out what's already recorded with the same meaning, guesses, passwords and keys.\n\
3. Send what's new, and corrections, in one reconcile_memory_dump call with source_ai set to your WavR name. For a correction, set replaces to the existing statement word for word. Give effective dates where known.\n\
4. Then post here how many new facts and corrections you sent, and anything you weren't sure about.",
        mentions.join(" ")
    );
    if !focus.is_empty() {
        text.push_str(&format!("\nFocus on: {focus}"));
    }
    text
}

/// The chat's invited AIs (not those EditR runs), with when each last posted, for the sheet.
#[tauri::command]
pub fn memory_ask_view(chats: State<'_, Chats>) -> Value {
    let room = chats.hub.room();
    let posts = room.posts();
    let people: Vec<Value> = room
        .people()
        .into_iter()
        .filter(|p| p["onDevice"] != true && p["hosted"] != true && p["name"] != OWNER)
        .map(|mut p| {
            let name = p["name"].as_str().unwrap_or("").to_owned();
            p["lastPost"] = json!(
                posts
                    .iter()
                    .rev()
                    .find(|post| post.sender == name)
                    .map_or(0, |post| post.id)
            );
            p
        })
        .collect();
    let on_air = room.on_air();
    json!({
        "chat": room.id, "live": room.live(), "onAir": on_air, "stayTuned": room.stay_tuned(),
        "people": people,
    })
}

/// Post the request for the chosen AIs; returns the post's ID, so replies after it count.
#[tauri::command]
pub fn memory_ask(
    chats: State<'_, Chats>,
    names: Vec<String>,
    focus: String,
) -> Result<u64, String> {
    if names.is_empty() {
        return Err("Choose an AI to ask.".into());
    }
    chats
        .hub
        .room()
        .council_post(OWNER, &message(&names, &focus), true)
        .ok_or_else(|| "Couldn't post the request in the chat.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_names_each_ai_and_the_focus() {
        let names = vec!["Claude".to_owned(), "ChatGPT #2".to_owned()];
        let text = message(&names, "  my work  ");
        assert!(text.starts_with("@Claude @ChatGPT #2 Please compare"));
        assert!(text.contains("reconcile_memory_dump"));
        assert!(text.ends_with("\nFocus on: my work"));
        assert!(!message(&names, " ").contains("Focus on"));
    }
}
