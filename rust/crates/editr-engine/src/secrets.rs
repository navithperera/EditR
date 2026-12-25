//! Secrets an import or an AI might try to save as a memory: API keys and tokens, private keys,
//! card numbers and written-down passwords. Once filed, every connected AI could read them, so
//! imports leave them out and AIs can't save them. The owner can still type one into a note.
//!
//! The checks look for the shape of a secret, not words about one: "uses a password manager"
//! and "rotates API keys monthly" pass.

/// Prefixes of well-known keys and tokens, with the shortest a real one is.
const PREFIXES: &[(&str, usize)] = &[
    ("sk-", 20),
    ("sk_live_", 20),
    ("sk_test_", 20),
    ("rk_live_", 20),
    ("pk_live_", 20),
    ("ghp_", 30),
    ("gho_", 30),
    ("ghu_", 30),
    ("ghs_", 30),
    ("github_pat_", 30),
    ("glpat-", 20),
    ("xoxb-", 20),
    ("xoxp-", 20),
    ("xapp-", 20),
    ("hf_", 30),
    ("AKIA", 20),
    ("ASIA", 20),
    ("AIza", 35),
    ("ya29.", 30),
];

/// The kinds of secret in `text`, such as "an API key", each named once.
pub fn find(text: &str) -> Vec<&'static str> {
    let mut kinds = vec![];
    let mut add = |k: &'static str| {
        if !kinds.contains(&k) {
            kinds.push(k)
        }
    };
    if text.contains("-----BEGIN") && text.contains("PRIVATE KEY") {
        add("a private key");
    }
    if text
        .split(|c: char| c.is_whitespace() || "\"'`,;()<>[]{}=:@&*|".contains(c))
        // "https://token@host" leaves the slashes on the token.
        .any(|t| key(t.trim_start_matches('/')))
    {
        add("an API key or token");
    }
    if card(text) {
        add("a card number");
    }
    if password(text) {
        add("a password");
    }
    kinds
}

fn key(token: &str) -> bool {
    let token = token.trim_end_matches(['.', '!', '?']);
    PREFIXES.iter().any(|(prefix, min)| {
        token.starts_with(prefix)
            && token.len() >= *min
            && token[prefix.len()..]
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            // Real keys mix letters and digits; "sk-learn-and-pandas-tutorials" doesn't.
            && token[prefix.len()..].bytes().any(|b| b.is_ascii_digit())
            && token[prefix.len()..].bytes().any(|b| b.is_ascii_alphabetic())
    })
}

/// A run of 15 or 16 digits, perhaps in groups split by spaces or dashes, that passes the
/// Luhn check and starts as cards do (3 to 6). Groups are of four digits, or of 4, 6 and 5 as
/// on American Express cards.
fn card(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() || (i > 0 && bytes[i - 1].is_ascii_alphanumeric()) {
            i += 1;
            continue;
        }
        let mut digits = vec![];
        let mut j = i;
        while j < bytes.len() {
            if bytes[j].is_ascii_digit() {
                digits.push(bytes[j] - b'0');
                j += 1;
            } else if (bytes[j] == b' ' || bytes[j] == b'-')
                && j + 1 < bytes.len()
                && bytes[j + 1].is_ascii_digit()
                && (digits.len() % 4 == 0
                    || (digits.len() == 10 && matches!(digits[..2], [3, 4 | 7])))
            {
                j += 1;
            } else {
                break;
            }
        }
        let ends_clean = j == bytes.len() || !bytes[j].is_ascii_alphanumeric();
        if ends_clean
            && matches!(digits.len(), 15 | 16)
            && (3..=6).contains(&digits[0])
            && luhn(&digits)
        {
            return true;
        }
        i = j.max(i + 1);
    }
    false
}

fn luhn(digits: &[u8]) -> bool {
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(n, &d)| {
            let d = d as u32;
            if n % 2 == 1 {
                if d * 2 > 9 { d * 2 - 9 } else { d * 2 }
            } else {
                d
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

/// "password: hunter2!", "passcode = 4471", "my wifi password is Tr0ub4dor": a word for a
/// password, then ":", "=" or "is", then something that looks like one (six or more characters
/// with a digit or symbol, or four or more digits for a PIN or passcode).
fn password(text: &str) -> bool {
    // ASCII only, so positions match `text`: some letters take more bytes in lowercase.
    let lower = text.to_ascii_lowercase();
    [
        "password",
        "passwd",
        "passcode",
        "passphrase",
        "pin code",
        "pin",
    ]
    .iter()
    .any(|word| {
        lower.match_indices(word).any(|(at, _)| {
            // A whole word: "spinning" holds "pin".
            let before = lower[..at].chars().next_back();
            if before.is_some_and(char::is_alphanumeric) {
                return false;
            }
            let rest = lower[at + word.len()..].trim_start();
            let Some(rest) = rest
                .strip_prefix(':')
                .or_else(|| rest.strip_prefix('='))
                .or_else(|| rest.strip_prefix("is "))
            else {
                return false;
            };
            // The value as written, with its original capitals.
            let start = text.len() - rest.len();
            let value: String = text[start..]
                .trim_start()
                .trim_start_matches(['"', '\'', '`'])
                .chars()
                .take_while(|c| !c.is_whitespace() && !"\"'`".contains(*c))
                .collect();
            let value = value.trim_end_matches(['.', ',', ';']);
            let digits = value.chars().filter(char::is_ascii_digit).count();
            let pin = word.contains("pin") || *word == "passcode";
            if pin {
                digits >= 4 && digits == value.chars().count()
            } else {
                value.chars().count() >= 6
                    && value
                        .chars()
                        .any(|c| c.is_ascii_digit() || !c.is_alphanumeric())
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_secrets() {
        assert_eq!(
            find("My OpenAI key is sk-proj-a8F2kq9LmZ0pQ7rT3vX1"),
            ["an API key or token"]
        );
        assert_eq!(
            find("token=ghp_9aB3cD4eF5gH6iJ7kL8mN9oP0qR1sT2uV3wX4"),
            ["an API key or token"]
        );
        assert_eq!(find("AWS: AKIAIOSFODNN7EXAMPLE"), ["an API key or token"]);
        assert_eq!(
            find("-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNz"),
            ["a private key"]
        );
        assert_eq!(
            find("Card 4111 1111 1111 1111, exp 08/29"),
            ["a card number"]
        );
        assert_eq!(find("Amex 378282246310005"), ["a card number"]);
        for amex in ["Amex 3782 822463 10005", "Amex 3782-822463-10005."] {
            assert_eq!(find(amex), ["a card number"], "{amex}");
        }
        for link in [
            "git clone https://ghp_9aB3cD4eF5gH6iJ7kL8mN9oP0qR1sT2uV3wX4@github.com/me/x",
            "https://me:ghp_9aB3cD4eF5gH6iJ7kL8mN9oP0qR1sT2uV3wX4@github.com/me/x",
            "https://maps.example.com/js?key=AIzaSyA1234567890abcdefghijklmnopqrstuvw&v=3",
            "The key is **sk-proj-a8F2kq9LmZ0pQ7rT3vX1**",
        ] {
            assert_eq!(find(link), ["an API key or token"], "{link}");
        }
        assert_eq!(find("Netflix password: Tr0ub4dor&3"), ["a password"]);
        assert_eq!(find("Their wifi password is hunter2!"), ["a password"]);
        assert_eq!(find("Phone passcode = 4471"), ["a password"]);
    }

    #[test]
    fn letters_that_grow_in_lowercase_are_safe() {
        assert!(find("pin: İİİİİİİİİİİ").is_empty());
        assert_eq!(find("İİİ password: Tr0ub4dor&3 İİİ"), ["a password"]);
    }

    #[test]
    fn leaves_ordinary_facts_alone() {
        for text in [
            "Uses a password manager and rotates API keys monthly.",
            "Their password is strong.",
            "Pinned the sk-learn version to 1.4.",
            "Learning sk-learn-and-pandas-tutorials this week.",
            "Phone number +61 412 345 678.",
            "Order 4111111111111112 shipped.",
            "Ran 10000 steps; loss 0.0042.",
            "Spinning class on Mondays; pin: the blue one.",
            "Student ID 2026123456789.",
            "Booked https://example.com/sk-bratislava-hotel-2026-offers for May.",
            "Reference 4782 822463 10005.",
        ] {
            assert!(find(text).is_empty(), "{text}: {:?}", find(text));
        }
    }
}
