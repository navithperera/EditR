//! Code blocks in a note are kept whole, whichever way memories around them are changed.
mod common;
use common::*;
use serde_json::json;

const CODE: &str = "```python\n## Setup\nx = 1\n\n- y\n```";

#[test]
fn filing_and_rearranging_never_split_a_code_block() {
    let v = Vault::open("", "direct");
    let path = "knowledge/pipeline.md";
    v.write(
        path,
        &format!("---\ntitle: Pipeline\n---\n# Pipeline\n\n- Runs nightly.\n\n{CODE}\n\n## Steps\n\n### Load\n\n- Reads the tide tables.\n\n{CODE}\n"),
    );
    reconcile(
        "claude",
        json!([{"topic": "Pipeline", "claim": "Writes its results to the harbour archive.", "category": "knowledge"}]),
    );
    let text = v.read(path);
    assert!(text.contains("harbour archive"), "{text}");
    assert_eq!(text.matches(CODE).count(), 2, "{text}");

    for op in [
        json!({"op": "remove_subsection", "section": "Steps", "subsection": "Load"}),
        json!({"op": "remove_section", "section": "Steps"}),
    ] {
        let read = call("outline read", json!({"path": path}));
        assert!(!read["groups"].to_string().contains("Setup"), "{read}");
        call(
            "outline edit",
            json!({"path": path, "content": json!({"version": read["version"], "ops": [op]}).to_string()}),
        );
        let text = v.read(path);
        assert_eq!(text.matches(CODE).count(), 2, "{text}");
        assert!(text.contains("Reads the tide tables."), "{text}");
    }
    assert!(!v.read("INDEX.md").contains("Setup"));
}

#[test]
fn an_import_from_another_computer_goes_around_a_code_block() {
    let local = format!("# X\n\n{CODE}\n\n## Setup\n\n- One.\n");
    let (text, added) = editr_engine::transfer::merge(&local, "# X\n\n## Setup\n\n- Two.\n");
    assert_eq!(added, 1);
    assert_eq!(
        text,
        format!("# X\n\n{CODE}\n\n## Setup\n\n- One.\n- Two.\n")
    );
}
