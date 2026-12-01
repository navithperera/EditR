//! Update only the managed block, preserving an adopted folder's instructions.
const START: &str = "<!-- EDITR:MODE_START -->";
const END: &str = "<!-- EDITR:MODE_END -->";

pub fn with_mode(original: &str, approval: bool) -> Result<String, &'static str> {
    let mode = if approval {
        "**Approval Queue** is active. Stage proposed changes in `_inbox/proposals/` for the owner to review."
    } else {
        "**Direct Edits** is active. Check the base version and apply authorized changes to the target note."
    };
    let line = if original.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let block = format!("{START}{line}{mode}{line}{END}");
    match (original.find(START), original.find(END)) {
        (None, None) => Ok(format!("{block}{line}{line}{original}")),
        (Some(start), Some(end))
            if start < end
                && original.matches(START).count() == 1
                && original.matches(END).count() == 1 =>
        {
            Ok(format!(
                "{}{}{}",
                &original[..start],
                block,
                &original[end + END.len()..]
            ))
        }
        _ => Err("Ambiguous EditR mode markers in AGENTS.md"),
    }
}

/// The text outside the managed block, to compare a vault's protocol with a shipped template.
pub fn without_mode(text: &str) -> String {
    match (text.find(START), text.find(END)) {
        (Some(start), Some(end)) if start < end => format!(
            "{}{}",
            &text[..start],
            text[end + END.len()..].trim_start_matches(['\r', '\n'])
        ),
        _ => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_adopted_text_and_line_endings() {
        let adopted = "# My vault\r\nKeep my instructions.\r\n";
        let first = with_mode(adopted, true).unwrap();
        let direct = with_mode(&first, false).unwrap();
        assert!(direct.ends_with(adopted));
        assert!(direct.contains("Direct Edits"));
        assert_eq!(with_mode(&direct, true).unwrap(), first);
        assert_eq!(with_mode(&direct, false).unwrap(), direct);
        assert!(with_mode(START, true).is_err());
    }
}
