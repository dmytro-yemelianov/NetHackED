//! The question the engine waits on (M4 A4): shown by every transport, answered
//! with [`Command::Answer`] or the `answer` text action. The engine gives every
//! word of the question ([`SimulationWorld::pending_question`]); nothing here
//! writes one.

use nethacked_sim::question::{QuestionKind, QuestionView};
use nethacked_sim::ActionAst;

use crate::command::{Answer, MenuItem, MenuMode, Plan, Prompt, PromptKind, Reply as CommandReply};
use crate::getobj::Answers;
use crate::session::AgentSession;

/// Text actions that answer the pending question.
pub const QUESTION_STEP_ACTIONS: &[&str] = &["answer", "answer_quit"];

/// The prompt a pending question comes to: yes/no(/quit), a line, or a menu.
pub(crate) fn prompt_of(q: &QuestionView) -> Prompt {
    let kind = match q.kind {
        QuestionKind::YesNo => PromptKind::YesNo {
            choices: "yn".into(),
        },
        QuestionKind::YesNoQuit => PromptKind::YesNo {
            choices: "ynq".into(),
        },
        QuestionKind::Text => PromptKind::Text,
        QuestionKind::Menu => PromptKind::Menu {
            items: q
                .rows
                .iter()
                .map(|r| MenuItem {
                    text: r.text.clone(),
                    keys: r.letter.to_string(),
                    ..MenuItem::default()
                })
                .collect(),
            mode: MenuMode::Any,
        },
    };
    Prompt {
        id: "question:answer".into(),
        text: q.text.clone(),
        kind,
    }
}

/// The reply an answer to a prompt of `kind` stands for; `None` when the
/// answer does not fit the question. Escape (`Cancel`) is `Quit`.
pub fn reply_of(kind: QuestionKind, answer: &Answer) -> Option<nethacked_core::Reply> {
    use nethacked_core::Reply;
    match (kind, answer) {
        (_, Answer::Cancel) => Some(Reply::Quit),
        (QuestionKind::YesNo | QuestionKind::YesNoQuit, Answer::YesNo('y')) => Some(Reply::Yes),
        (QuestionKind::YesNo | QuestionKind::YesNoQuit, Answer::YesNo('n')) => Some(Reply::No),
        (QuestionKind::YesNoQuit, Answer::YesNo('q')) => Some(Reply::Quit),
        (QuestionKind::Text, Answer::Text(s)) => Some(Reply::Text(s.clone())),
        (QuestionKind::Menu, answer) => answer.picks().map(Reply::Picks),
        _ => None,
    }
}

/// The `answer` text action's `text`, read for a question of `kind`: `y`,
/// `n` or, where the question has it, `q` (or the word); a line; `row[:count]`
/// words (row from 0, count 0 or none: all of it).
fn reply_from_text(kind: QuestionKind, text: &str) -> Result<nethacked_core::Reply, String> {
    use nethacked_core::Reply;
    match kind {
        QuestionKind::YesNo | QuestionKind::YesNoQuit => {
            let quits = kind == QuestionKind::YesNoQuit;
            match text.trim().to_ascii_lowercase().as_str() {
                "y" | "yes" => Ok(Reply::Yes),
                "n" | "no" => Ok(Reply::No),
                "q" | "quit" if quits => Ok(Reply::Quit),
                other if quits => Err(format!("answer y, n or q, not '{other}'")),
                other => Err(format!("answer y or n, not '{other}'")),
            }
        }
        QuestionKind::Text => Ok(Reply::Text(text.to_string())),
        QuestionKind::Menu => {
            let mut picks = Vec::new();
            for word in text.split_whitespace() {
                let (row, count) = word.split_once(':').unwrap_or((word, "0"));
                let row = row.parse().map_err(|_| format!("bad row '{word}'"))?;
                let count = count.parse().map_err(|_| format!("bad count '{word}'"))?;
                picks.push((row, count));
            }
            Ok(Reply::Picks(picks))
        }
    }
}

impl AgentSession {
    /// The question the hero must answer before anything else, if any.
    pub fn pending_question(&self) -> Option<QuestionView> {
        self.world().pending_question()
    }

    /// The `answer` and `answer_quit` text actions. `None`: another name.
    pub(crate) fn answer_action(
        &self,
        name: &str,
        text: Option<&str>,
    ) -> Option<Result<ActionAst, String>> {
        let name = name.trim().to_ascii_lowercase();
        if !QUESTION_STEP_ACTIONS.contains(&name.as_str()) {
            return None;
        }
        // Nobody asked: the engine says nothing and spends nothing.
        let Some(q) = self.pending_question() else {
            return Some(Ok(ActionAst::Answer(nethacked_core::Reply::Quit)));
        };
        let reply = if name == "answer_quit" {
            Ok(nethacked_core::Reply::Quit)
        } else {
            reply_from_text(q.kind, text.unwrap_or(""))
        };
        Some(reply.map(ActionAst::Answer))
    }

    /// C `yn_function`, `getlin`, `select_menu` of the pending question
    /// ([`Command::Answer`](crate::Command::Answer)).
    #[allow(clippy::result_large_err)]
    pub(crate) fn ask_answer(&self, answers: &mut Answers) -> Result<Plan, CommandReply> {
        let Some(q) = self.pending_question() else {
            return Err(crate::command::refuse(""));
        };
        match answers.take() {
            None => Err(CommandReply::Ask(prompt_of(&q))),
            Some(a) => match reply_of(q.kind, a) {
                Some(r) => Ok(Plan::Act(ActionAst::Answer(r))),
                None => Err(crate::command::refuse("")),
            },
        }
    }
}
