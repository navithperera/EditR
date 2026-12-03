//! MixR: several AIs answer as one, as on the Mac (`MixRCouncil.swift`).
//!
//! A council of members works on each question. The strongest member, first in the leader
//! order, leads: it drafts, asks the others to check and add, and writes the final answer.
//! After each round every member rates the lead's work and may call for a new lead. A lead is
//! replaced only when most members call for it in several reviews in a row (inertia) and enough
//! rounds have passed since the last change (cooldown); the challenger is the highest-ranked
//! member who called for the change. The effort budget limits rounds, time and usage.
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How much the council may spend on one question. Saved as `mixrBudget`, as on the Mac.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Budget {
    pub mode: Mode,
    /// The Quick (0) to Thorough (1) slider.
    pub level: f64,
    pub rounds: u32,
    pub minutes: f64,
    /// Estimated tokens, counting every prompt and reply at about four characters per token.
    pub tokens: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Simple,
    Rounds,
    Time,
    Usage,
}

impl Default for Budget {
    fn default() -> Self {
        Budget {
            mode: Mode::Simple,
            level: 0.4,
            rounds: 3,
            minutes: 4.0,
            tokens: 120_000,
        }
    }
}

impl Budget {
    pub fn max_rounds(&self) -> u32 {
        match self.mode {
            Mode::Simple => 1 + (self.level * 5.0).round() as u32,
            Mode::Rounds => self.rounds.max(1),
            Mode::Time | Mode::Usage => 12,
        }
    }
    pub fn time_limit(&self) -> Duration {
        Duration::from_secs_f64(match self.mode {
            Mode::Simple => 60.0 + self.level * 840.0,
            Mode::Time => self.minutes.max(0.5) * 60.0,
            Mode::Rounds | Mode::Usage => 3600.0,
        })
    }
    pub fn token_limit(&self) -> u64 {
        match self.mode {
            Mode::Simple => (30_000.0 + self.level * 370_000.0) as u64,
            Mode::Usage => self.tokens.max(5_000),
            Mode::Rounds | Mode::Time => 10_000_000,
        }
    }
    /// The slider's position in words.
    pub fn level_name(&self) -> &'static str {
        match self.level {
            l if l < 0.2 => "Quick",
            l if l < 0.45 => "Light",
            l if l < 0.7 => "Balanced",
            l if l < 0.9 => "Deep",
            _ => "Thorough",
        }
    }
    pub fn summary(&self) -> String {
        let rounds = |n: u32| format!("{n} {}", if n == 1 { "round" } else { "rounds" });
        match self.mode {
            Mode::Simple => format!(
                "Up to {} · {} min · about {}k tokens",
                rounds(self.max_rounds()),
                self.time_limit().as_secs() / 60,
                self.token_limit() / 1000
            ),
            Mode::Rounds => rounds(self.max_rounds()),
            Mode::Time => format!("Up to {} min", self.minutes as u64),
            Mode::Usage => format!("About {}k tokens", self.tokens / 1000),
        }
    }
}

/// When the council may change its lead. Saved as `mixrLeadership`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Leadership {
    /// Rounds that must pass after a change before the next one.
    pub cooldown: u32,
    /// Reviews in a row in which most members must call for a change: the council's inertia.
    pub inertia: u32,
}

impl Default for Leadership {
    fn default() -> Self {
        Leadership {
            cooldown: 2,
            inertia: 2,
        }
    }
}

pub type Reply<'a> = Pin<Box<dyn Future<Output = Result<String, String>> + Send + 'a>>;

/// A council member EditR runs: Claude Code, Codex, Gemini or an LM Studio model.
pub trait Seat: Send + Sync {
    fn name(&self) -> &str;
    fn reply(&self, prompt: String) -> Reply<'_>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Leader,
    Member,
    System,
}

/// Something that happened in the council, shown live and under the answer.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Event {
    pub round: u32,
    pub speaker: String,
    pub role: Role,
    pub text: String,
}

/// The council's answer and how it got there.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub answer: String,
    pub events: Vec<Event>,
    pub rounds: u32,
    /// Every lead, in order; more than one means the lead changed.
    pub leaders: Vec<String>,
    pub tokens: u64,
    pub stopped_by: String,
    /// Seconds the council worked.
    pub seconds: f64,
}

/// A member's review of the lead's draft.
#[derive(Clone, Debug, PartialEq)]
pub struct Review {
    pub contribution: String,
    pub score: u8,
    pub challenge: bool,
    pub ready: bool,
}

impl Review {
    /// Read a member's reply: its text, then a last line of JSON with score, challenge and ready.
    pub fn parse(reply: &str) -> Review {
        let mut review = Review {
            contribution: reply.trim().to_owned(),
            score: 3,
            challenge: false,
            ready: false,
        };
        let (Some(open), Some(close)) = (reply.rfind('{'), reply.rfind('}')) else {
            return review;
        };
        if open >= close {
            return review;
        }
        let Ok(serde_json::Value::Object(json)) = serde_json::from_str(&reply[open..=close]) else {
            return review;
        };
        if let Some(score) = json.get("score").and_then(|s| s.as_f64()) {
            review.score = score.round().clamp(1.0, 5.0) as u8;
        }
        review.challenge = json.get("challenge").and_then(|v| v.as_bool()) == Some(true);
        review.ready = json.get("ready").and_then(|v| v.as_bool()) == Some(true);
        review.contribution = reply[..open].trim().to_owned();
        review
    }
}

/// A lead's reply: the draft, and what it asks the members after a line starting "ASKS:".
pub fn split(reply: &str) -> (String, String) {
    let lower = reply.to_ascii_lowercase();
    match lower.rfind("\nasks:") {
        Some(at) => (
            reply[..at].trim().to_owned(),
            reply[at + 6..].trim().to_owned(),
        ),
        None => (reply.trim().to_owned(), String::new()),
    }
}

fn estimate(prompt: &str, reply: &str) -> u64 {
    ((prompt.chars().count() + reply.chars().count()) / 4) as u64
}

/// Runs one question through the council. Dropping the future stops every member.
pub struct Council {
    seats: Vec<Arc<dyn Seat>>,
    budget: Budget,
    leadership: Leadership,
    /// Time since the council started; a test can make time pass faster.
    elapsed: Box<dyn Fn(Instant) -> Duration + Send + Sync>,
    on_event: Box<dyn Fn(&Event) + Send + Sync>,
    events: Vec<Event>,
    tokens: u64,
}

impl Council {
    /// `seats` are in leader order, strongest first.
    pub fn new(seats: Vec<Arc<dyn Seat>>, budget: Budget, leadership: Leadership) -> Council {
        Council {
            seats,
            budget,
            leadership,
            elapsed: Box::new(|started| started.elapsed()),
            on_event: Box::new(|_| {}),
            events: Vec::new(),
            tokens: 0,
        }
    }
    pub fn on_event(mut self, f: impl Fn(&Event) + Send + Sync + 'static) -> Council {
        self.on_event = Box::new(f);
        self
    }
    pub fn clock(mut self, f: impl Fn(Instant) -> Duration + Send + Sync + 'static) -> Council {
        self.elapsed = Box::new(f);
        self
    }

    fn note(&mut self, round: u32, speaker: &str, role: Role, text: String) {
        let event = Event {
            round,
            speaker: speaker.to_owned(),
            role,
            text,
        };
        (self.on_event)(&event);
        self.events.push(event);
    }

    fn roster(&self) -> String {
        self.seats
            .iter()
            .map(|s| s.name())
            .collect::<Vec<_>>()
            .join(", ")
    }

    async fn ask(&mut self, lead: usize, prompt: String) -> Result<String, String> {
        let seat = self.seats[lead].clone();
        let reply = seat.reply(prompt.clone()).await?;
        self.tokens += estimate(&prompt, &reply);
        Ok(reply)
    }

    pub async fn run(mut self, question: &str, context: &str) -> Outcome {
        let started = Instant::now();
        if self.seats.is_empty() {
            return Outcome {
                answer: "No council members are on. Turn one on in MixR's member list.".into(),
                events: Vec::new(),
                rounds: 0,
                leaders: Vec::new(),
                tokens: 0,
                stopped_by: "no members".into(),
                seconds: 0.0,
            };
        }
        let mut lead = 0;
        let mut leaders = vec![self.seats[0].name().to_owned()];
        let mut draft = String::new();
        let mut asks;
        let mut feedback: Vec<(String, Review)> = Vec::new();
        let mut streak = 0u32;
        let mut last_change = 0u32;
        let mut round = 0u32;
        let mut stopped_by = "rounds";
        let opening = format!(
            "{} leads. Members: {}.",
            self.seats[lead].name(),
            self.roster()
        );
        self.note(0, "MixR", Role::System, opening);

        loop {
            let over = if round >= self.budget.max_rounds() {
                Some("rounds")
            } else if (self.elapsed)(started) >= self.budget.time_limit() {
                Some("time")
            } else if self.tokens >= self.budget.token_limit() {
                Some("usage")
            } else {
                None
            };
            if let Some(reason) = over {
                stopped_by = reason;
                break;
            }
            round += 1;
            // The lead drafts. A lead that fails hands over to the next member.
            let prompt = self.lead_prompt(question, context, &draft, &feedback);
            match self.ask(lead, prompt).await {
                Ok(reply) => {
                    (draft, asks) = split(&reply);
                    let name = self.seats[lead].name().to_owned();
                    let shown = if asks.is_empty() {
                        draft.clone()
                    } else {
                        format!("{draft}\n\nAsks: {asks}")
                    };
                    self.note(round, &name, Role::Leader, shown);
                }
                Err(error) => {
                    let name = self.seats[lead].name().to_owned();
                    self.note(
                        round,
                        &name,
                        Role::System,
                        format!("{name} couldn't answer: {error}"),
                    );
                    self.seats.remove(lead);
                    if self.seats.is_empty() {
                        break;
                    }
                    lead = 0;
                    leaders.push(self.seats[lead].name().to_owned());
                    last_change = round;
                    continue;
                }
            }
            let members: Vec<usize> = (0..self.seats.len()).filter(|&i| i != lead).collect();
            if members.is_empty() {
                // A council of one: its draft is the answer.
                let only = self.seats[lead].name().to_owned();
                self.note(
                    round,
                    "MixR",
                    Role::System,
                    format!("{only} is the only member, so its draft is the answer."),
                );
                return Outcome {
                    answer: draft,
                    events: self.events,
                    rounds: round,
                    leaders,
                    tokens: self.tokens,
                    stopped_by: "one member".into(),
                    seconds: (self.elapsed)(started).as_secs_f64(),
                };
            }
            // Members review in parallel.
            let lead_name = self.seats[lead].name().to_owned();
            let prompts: Vec<(usize, String)> = members
                .iter()
                .map(|&i| {
                    let me = self.seats[i].name().to_owned();
                    (
                        i,
                        self.member_prompt(&me, question, context, &lead_name, &draft, &asks),
                    )
                })
                .collect();
            let replies = futures_util::future::join_all(prompts.iter().map(|(i, prompt)| {
                let seat = self.seats[*i].clone();
                let prompt = prompt.clone();
                async move { seat.reply(prompt).await }
            }))
            .await;
            feedback.clear();
            let mut failed = Vec::new();
            for ((i, prompt), result) in prompts.iter().zip(replies) {
                let name = self.seats[*i].name().to_owned();
                match result {
                    Ok(text) => {
                        self.tokens += estimate(prompt, &text);
                        let review = Review::parse(&text);
                        let shown = format!(
                            "{}\n\nRates the lead {}/5{}{}",
                            review.contribution,
                            review.score,
                            if review.challenge {
                                " · calls for a new lead"
                            } else {
                                ""
                            },
                            if review.ready { " · ready" } else { "" }
                        );
                        self.note(round, &name, Role::Member, shown);
                        feedback.push((name, review));
                    }
                    Err(error) => {
                        self.note(
                            round,
                            &name,
                            Role::System,
                            format!("{name} couldn't answer: {error}"),
                        );
                        failed.push(*i);
                    }
                }
            }
            for i in failed.into_iter().rev() {
                self.seats.remove(i);
            }
            lead = self
                .seats
                .iter()
                .position(|s| s.name() == lead_name)
                .unwrap_or(0);
            if feedback.is_empty() {
                continue;
            }
            // Leadership: change only with consensus, held for `inertia` reviews, after the cooldown.
            let calls: Vec<&String> = feedback
                .iter()
                .filter(|(_, r)| r.challenge)
                .map(|(n, _)| n)
                .collect();
            streak = if calls.len() * 2 > feedback.len() {
                streak + 1
            } else {
                0
            };
            let challenger = calls
                .iter()
                .filter_map(|name| self.seats.iter().position(|s| s.name() == name.as_str()))
                .min();
            if streak >= self.leadership.inertia.max(1)
                && round - last_change >= self.leadership.cooldown
                && let Some(challenger) = challenger
            {
                let text = format!(
                    "Most members called for a new lead {streak} times in a row. {} takes over from {}.",
                    self.seats[challenger].name(),
                    self.seats[lead].name()
                );
                self.note(round, "MixR", Role::System, text);
                lead = challenger;
                leaders.push(self.seats[lead].name().to_owned());
                last_change = round;
                streak = 0;
            }
            // Done early when every member says the draft is ready.
            if feedback.iter().all(|(_, r)| r.ready) {
                stopped_by = "consensus";
                break;
            }
        }
        // The lead writes the one answer, using the draft and the last feedback.
        let mut answer = draft.clone();
        if !self.seats.is_empty() {
            let writer = if lead < self.seats.len() { lead } else { 0 };
            let prompt = self.final_prompt(question, context, &draft, &feedback);
            if let Ok(last) = self.ask(writer, prompt).await {
                answer = last.trim().to_owned();
            }
        }
        if answer.is_empty() {
            answer =
                "The council couldn't produce an answer. Check that its members are signed in."
                    .into();
        }
        Outcome {
            answer,
            events: self.events,
            rounds: round,
            leaders,
            tokens: self.tokens,
            stopped_by: stopped_by.into(),
            seconds: (self.elapsed)(started).as_secs_f64(),
        }
    }

    fn conversation(context: &str) -> String {
        if context.is_empty() {
            String::new()
        } else {
            format!("\nConversation so far:\n{context}\n")
        }
    }

    fn inputs(feedback: &[(String, Review)]) -> String {
        feedback
            .iter()
            .map(|(name, review)| format!("{name}: {}", review.contribution))
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    fn lead_prompt(
        &self,
        question: &str,
        context: &str,
        draft: &str,
        feedback: &[(String, Review)],
    ) -> String {
        let mut p = format!(
            "You lead a council of AI assistants ({}) that answers the user as one assistant called MixR. \
             Work out the best possible answer.\n{}\nQuestion:\n{question}",
            self.roster(),
            Self::conversation(context)
        );
        if draft.is_empty() {
            p += "\n\nWrite a first draft of the answer.";
        } else {
            p += &format!(
                "\n\nYour previous draft:\n{draft}\n\nThe members' input:\n{}\n\nUse what is right in their input, \
                 fix what is wrong, and write an improved draft.",
                Self::inputs(feedback)
            );
        }
        p += "\nThen add a last line starting with ASKS: saying what the members should check or add.";
        p
    }

    fn member_prompt(
        &self,
        me: &str,
        question: &str,
        context: &str,
        lead: &str,
        draft: &str,
        asks: &str,
    ) -> String {
        let asks = if asks.is_empty() {
            String::new()
        } else {
            format!("\nThe lead asks: {asks}\n")
        };
        format!(
            "You are {me}, a member of a council of AI assistants ({}) answering the user as one assistant \
             called MixR. {lead} leads.\n{}\nQuestion:\n{question}\n\nThe lead's draft:\n{draft}\n{asks}\n\
             Say briefly and specifically what the draft gets wrong, misses or could do better, from your own \
             knowledge. Don't rewrite the whole answer. Then end with one line of JSON only: \
             {{\"score\": 1 to 5 for the lead's draft and direction, \"challenge\": true if the council would do \
             better with a different lead, \"ready\": true if the draft is ready to send}}",
            self.roster(),
            Self::conversation(context)
        )
    }

    fn final_prompt(
        &self,
        question: &str,
        context: &str,
        draft: &str,
        feedback: &[(String, Review)],
    ) -> String {
        format!(
            "You lead a council of AI assistants that answers as one assistant called MixR. Write the final answer \
             to the user in one voice, using the best of your draft and the members' last input. Don't mention the \
             council, its members or this process.\n{}\nQuestion:\n{question}\n\nYour draft:\n{draft}\n\n\
             The members' last input:\n{}",
            Self::conversation(context),
            Self::inputs(feedback)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// A member that answers from a script: drafts, reviews and final answers by prompt.
    struct Scripted {
        name: String,
        review: String,
        fail: bool,
        prompts: Arc<Mutex<Vec<(String, String)>>>,
    }

    impl Seat for Scripted {
        fn name(&self) -> &str {
            &self.name
        }
        fn reply(&self, prompt: String) -> Reply<'_> {
            Box::pin(async move {
                self.prompts
                    .lock()
                    .unwrap()
                    .push((self.name.clone(), prompt.clone()));
                if self.fail {
                    return Err("not signed in".into());
                }
                Ok(if prompt.contains("Write the final answer") {
                    format!("Final by {}", self.name)
                } else if prompt.contains("end with one line of JSON") {
                    self.review.clone()
                } else {
                    format!("Draft by {}\nASKS: check it", self.name)
                })
            })
        }
    }

    fn seat(
        name: &str,
        review: &str,
        fail: bool,
        log: &Arc<Mutex<Vec<(String, String)>>>,
    ) -> Arc<dyn Seat> {
        Arc::new(Scripted {
            name: name.into(),
            review: review.into(),
            fail,
            prompts: log.clone(),
        })
    }

    const READY: &str = "Fine.\n{\"score\": 5, \"challenge\": false, \"ready\": true}";
    const NOT_READY: &str = "Add more.\n{\"score\": 3, \"challenge\": false, \"ready\": false}";
    const CHALLENGE: &str = "Wrong lead.\n{\"score\": 2, \"challenge\": true, \"ready\": false}";

    #[test]
    fn reviews_and_drafts_are_read() {
        let r = Review::parse("Good, but cite it.\n{\"score\": 4.6, \"challenge\": true}");
        assert_eq!(r.contribution, "Good, but cite it.");
        assert_eq!((r.score, r.challenge, r.ready), (5, true, false));
        let plain = Review::parse("No JSON here");
        assert_eq!(
            (plain.score, plain.contribution.as_str()),
            (3, "No JSON here")
        );
        assert_eq!(Review::parse("x {\"score\": 9}").score, 5);
        assert_eq!(
            split("The draft.\nasks: check facts"),
            ("The draft.".into(), "check facts".into())
        );
        assert_eq!(
            split("Only a draft"),
            ("Only a draft".into(), String::new())
        );
    }

    #[test]
    fn budgets_match_the_mac() {
        let b = Budget::default();
        assert_eq!(b.max_rounds(), 3);
        assert_eq!(b.time_limit().as_secs(), 396);
        assert_eq!(b.token_limit(), 178_000);
        assert_eq!(b.level_name(), "Light");
        assert_eq!(b.summary(), "Up to 3 rounds · 6 min · about 178k tokens");
        let rounds = Budget {
            mode: Mode::Rounds,
            rounds: 1,
            ..b.clone()
        };
        assert_eq!(rounds.summary(), "1 round");
        let saved: Budget = serde_json::from_str(r#"{"mode":"usage","tokens":1000}"#).unwrap();
        assert_eq!((saved.token_limit(), saved.max_rounds()), (5_000, 12));
    }

    #[tokio::test]
    async fn everyone_ready_ends_early_and_the_lead_answers() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let seats = vec![seat("A", READY, false, &log), seat("B", READY, false, &log)];
        let events = Arc::new(Mutex::new(0));
        let counted = events.clone();
        let outcome = Council::new(seats, Budget::default(), Leadership::default())
            .on_event(move |_| *counted.lock().unwrap() += 1)
            .run("Why?", "")
            .await;
        assert_eq!(outcome.answer, "Final by A");
        assert_eq!(outcome.stopped_by, "consensus");
        assert_eq!(outcome.rounds, 1);
        assert_eq!(outcome.leaders, ["A"]);
        assert_eq!(*events.lock().unwrap(), outcome.events.len());
        assert!(outcome.events[1].text.ends_with("Asks: check it"));
        assert!(
            outcome.events[2]
                .text
                .ends_with("Rates the lead 5/5 · ready")
        );
        assert!(outcome.tokens > 0);
        let prompts = log.lock().unwrap();
        assert!(
            prompts[1].1.contains("You are B") && prompts[1].1.contains("The lead asks: check it")
        );
    }

    #[tokio::test]
    async fn the_lead_changes_only_after_inertia_and_cooldown() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let seats = vec![
            seat("A", NOT_READY, false, &log),
            seat("B", CHALLENGE, false, &log),
            seat("C", CHALLENGE, false, &log),
        ];
        let budget = Budget {
            mode: Mode::Rounds,
            rounds: 4,
            ..Budget::default()
        };
        let outcome = Council::new(seats, budget, Leadership::default())
            .run("Q", "")
            .await;
        // Rounds 1 and 2 both call for a change: B, the highest-ranked caller, takes over.
        assert_eq!(outcome.leaders, ["A", "B"]);
        assert_eq!(outcome.rounds, 4);
        assert_eq!(outcome.stopped_by, "rounds");
        let change = outcome
            .events
            .iter()
            .find(|e| e.text.contains("takes over"))
            .unwrap();
        assert_eq!(change.round, 2);
        assert_eq!(outcome.answer, "Final by B");
    }

    #[tokio::test]
    async fn failing_members_leave_and_a_lone_member_answers() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let seats = vec![
            seat("A", READY, true, &log),
            seat("B", READY, false, &log),
            seat("C", READY, true, &log),
        ];
        let outcome = Council::new(seats, Budget::default(), Leadership::default())
            .run("Q", "Owner: hi")
            .await;
        // A fails as lead, B takes over; C fails its review; B is left alone.
        assert_eq!(outcome.leaders, ["A", "B"]);
        assert_eq!(outcome.stopped_by, "one member");
        assert_eq!(outcome.answer, "Draft by B");
        assert!(
            outcome
                .events
                .iter()
                .any(|e| e.text == "C couldn't answer: not signed in")
        );
        assert!(
            log.lock().unwrap()[0]
                .1
                .contains("Conversation so far:\nOwner: hi")
        );

        let none = Council::new(Vec::new(), Budget::default(), Leadership::default())
            .run("Q", "")
            .await;
        assert_eq!(none.stopped_by, "no members");
        let all_fail = Council::new(
            vec![seat("A", READY, true, &log)],
            Budget::default(),
            Leadership::default(),
        )
        .run("Q", "")
        .await;
        assert!(
            all_fail
                .answer
                .starts_with("The council couldn't produce an answer.")
        );
    }

    #[tokio::test]
    async fn time_runs_out() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let seats = vec![
            seat("A", NOT_READY, false, &log),
            seat("B", NOT_READY, false, &log),
        ];
        let budget = Budget {
            mode: Mode::Time,
            minutes: 1.0,
            ..Budget::default()
        };
        let ticks = Arc::new(Mutex::new(0u64));
        let outcome = Council::new(seats, budget, Leadership::default())
            .clock(move |_| {
                let mut t = ticks.lock().unwrap();
                *t += 25;
                Duration::from_secs(*t)
            })
            .run("Q", "")
            .await;
        assert_eq!(outcome.stopped_by, "time");
        assert_eq!(outcome.rounds, 2);
    }
}
