//! What does not leave the hero's hands (C do.c `canletgo`).

use nethacked_types::Locale;

use crate::Messages;

impl Messages {
    /// C `canletgo` (do.c), of a cursed loadstone; only a throw is of one
    /// of the stack.
    pub fn cannot_leave_stone(verb: &str, many: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let any = if many && verb == "throw" {
                    " any of"
                } else {
                    ""
                };
                let s = if many { "s" } else { "" };
                format!("For some reason, you cannot {verb}{any} the stone{s}!")
            }
            Locale::Uk if many => "Чомусь ви не можете позбутися цих каменів!".into(),
            Locale::Uk => "Чомусь ви не можете позбутися цього каменя!".into(),
        }
    }
}
