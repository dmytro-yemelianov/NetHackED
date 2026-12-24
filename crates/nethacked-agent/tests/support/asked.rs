//! A staged way into each question of M6A's waves 1 and 2.

use nethacked_agent::{ActionArgs, AgentSession};

/// What the question's text holds.
pub struct Text(&'static str);

impl Text {
    pub fn is_match(&self, text: &str) -> bool {
        text.contains(self.0)
    }
}

pub struct Asked {
    pub name: &'static str,
    pub stage: &'static str,
    /// The text action that raises the question, and its argument.
    pub action: (&'static str, Option<usize>, Option<&'static str>),
    pub text: Text,
    pub answer: &'static str,
}

impl Asked {
    /// A session that is asked the question.
    pub fn asked(&self) -> AgentSession {
        let mut s = AgentSession::new(42).unwrap();
        s.set_dev(true);
        s.stage(self.stage).unwrap();
        let (name, index, direction) = self.action;
        // the item the stage gave is the last carried
        let last = s.inventory().len() - 1;
        let args = ActionArgs {
            index: index.map(|_| last),
            // `untrap` here: the hero's own square
            target: direction.map(|_| here(&s)),
            player: Some(s.world().hero_coord()),
            ..ActionArgs::default()
        };
        s.step_named(name, &args).unwrap();
        s
    }
}

fn here(s: &AgentSession) -> (usize, usize) {
    let at = s.world().hero_coord();
    (at.x, at.y)
}

pub const CASES: [Asked; 8] = [
    Asked {
        name: "Direction",
        stage: r#"{"items":[{"name":"lock pick"}]}"#,
        action: ("apply", Some(0), None),
        text: Text("In what direction?"),
        answer: ".",
    },
    Asked {
        name: "Feature",
        stage: r#"{"terrain":[{"kind":"fountain"}]}"#,
        action: ("quaff", None, None),
        text: Text("Drink from the fountain?"),
        answer: "y",
    },
    Asked {
        name: "Lock",
        stage: r#"{"items":[{"name":"dagger","worn":"wield"}],"terrain":[{"kind":"box"}]}"#,
        action: ("force", None, None),
        text: Text("force its lock?"),
        answer: "y",
    },
    Asked {
        name: "Untrap",
        stage: r#"{"terrain":[{"kind":"box"}]}"#,
        action: ("untrap", None, Some("here")),
        text: Text("Check it for traps?"),
        answer: "n",
    },
    Asked {
        name: "Trap",
        stage: r#"{"terrain":[{"kind":"hole","dx":1,"seen":true}]}"#,
        action: ("move_east", None, None),
        text: Text("hole"),
        answer: "n",
    },
    Asked {
        name: "Teleport",
        stage: r#"{"intrinsics":[{"prop":"Teleport_control"}],
            "items":[{"name":"scroll of teleportation","buc":"cursed"}]}"#,
        action: ("read", Some(0), None),
        text: Text("To what level"),
        answer: "1",
    },
    Asked {
        name: "Loot",
        stage: r#"{"terrain":[{"kind":"box","unlocked":true}]}"#,
        action: ("loot", None, None),
        text: Text("Do what with"),
        answer: "1",
    },
    Asked {
        name: "Tip",
        stage: r#"{"terrain":[{"kind":"box","unlocked":true}]}"#,
        action: ("tip", None, None),
        text: Text("here, tip it?"),
        answer: "q",
    },
];
