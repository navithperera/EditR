//! The MixR council end to end with the stand-in Claude Code, Codex and agy (examples/fake_ai.rs):
//! members found on disk, seats built from the roster, a round of drafts and reviews, and the
//! lead's final answer.
mod common;

use editr_app::ai::council::{Budget, Council, Leadership};
use editr_app::ai::setup::{Engine, Setup};
use serde_json::{Map, Value};

#[tokio::test(flavor = "multi_thread")]
async fn a_council_of_stand_ins_answers_as_one() {
    let (dir, tools) = common::stand_ins();
    let mut setup = Setup::from_settings(&Map::new());
    // Nothing listens on port 9, so LM Studio has no models.
    setup.servers = editr_app::ai::lmstudio::Servers {
        lm_studio: "127.0.0.1:9".into(),
        ollama: "127.0.0.1:9".into(),
    };
    setup
        .discover(&[dir.path().to_path_buf()], "gpt-test")
        .await;
    assert_eq!(setup.tools.len(), tools.len());
    // Phi-4-mini, when it's downloaded on this PC, joins as a local model.
    setup.roster.retain(|m| m.engine != Engine::LmStudio);
    let engines: Vec<Engine> = setup.roster.iter().map(|m| m.engine).collect();
    assert_eq!(engines, [Engine::Claude, Engine::Codex, Engine::Gemini]);
    assert_eq!(setup.catalog.codex[0].name, "GPT Test");
    let names: Vec<String> = setup.roster.iter().map(|m| setup.name(m)).collect();
    assert_eq!(names, ["Claude Opus 5.5", "GPT Test", "Gemini Test"]);

    let seats = setup.seats(false);
    assert_eq!(seats.len(), 3);
    let outcome = Council::new(seats, Budget::default(), Leadership::default())
        .run("What is a memory vault?", "")
        .await;
    assert_eq!(outcome.answer, "The council's final answer.");
    assert_eq!(outcome.stopped_by, "consensus");
    assert_eq!(outcome.leaders, ["Claude Opus 5.5"]);
    assert_eq!(
        outcome.events.len(),
        4,
        "the opening, a draft and two reviews"
    );
    assert!(outcome.events[1].text.starts_with("Claude's draft."));

    // Every call ran with the member's model and effort, and no web search.
    let calls: Vec<Value> = std::fs::read_to_string(dir.path().join("calls.jsonl"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let claude: Vec<&Value> = calls.iter().filter(|c| c["kind"] == "claude").collect();
    assert_eq!(claude.len(), 2, "Claude drafts and writes the final answer");
    let args = claude[0]["args"].to_string();
    assert!(args.contains("\"opus\"") && args.contains("\"high\"") && !args.contains("WebSearch"));
    assert!(
        calls
            .iter()
            .any(|c| c["kind"] == "codex" && c["args"].to_string().contains("gpt-test"))
    );

    // Settings saved and read back give the same roster.
    let mut saved = Map::new();
    for (key, value) in setup.to_settings() {
        saved.insert(key.into(), value);
    }
    let again = Setup::from_settings(&saved);
    assert_eq!(again.roster, setup.roster);
}
