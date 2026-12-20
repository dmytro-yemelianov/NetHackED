//! The lines of C do.c `cmd_safety_prevention` (card Q2, F189): a search or a
//! rest the hero is refused while a monster stands next to her or a deadly
//! illness runs.

use nethacked_types::Locale;

use crate::Messages;

/// The command `cmd_safety_prevention` guards: C `dosearch` or `donull`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafeCmd {
    /// C detect.c `dosearch`: "Searching", "another search".
    Search,
    /// C do.c `donull`: "Waiting", "a no-op (to rest)".
    Wait,
}

impl Messages {
    /// C `cmd_safety_prevention`'s `Norep("%s%s", act, buf)` with
    /// `iflags.cmdassist` (on by default): "You already found a monster.  Use
    /// 'm' prefix to force another search." The prefix is `do_reqmenu`'s key.
    pub fn safety_monster_nearby(cmd: SafeCmd, locale: Locale) -> &'static str {
        match (locale, cmd) {
            (Locale::En, SafeCmd::Search) => {
                "You already found a monster.  Use 'm' prefix to force another search."
            }
            (Locale::En, SafeCmd::Wait) => {
                "Are you waiting to get hit?  Use 'm' prefix to force a no-op (to rest)."
            }
            (Locale::Uk, SafeCmd::Search) => {
                "Ви вже знайшли монстра.  Префікс 'm' змусить шукати ще раз."
            }
            (Locale::Uk, SafeCmd::Wait) => {
                "Чекаєте, поки вас ударять?  Префікс 'm' змусить нічого не робити (відпочити)."
            }
        }
    }

    /// C `cmd_safety_prevention`'s `Norep("%s doesn't feel like a good idea
    /// right now.", ucverb)` while stoned, slimed, strangled or sick.
    pub fn safety_danger(cmd: SafeCmd, locale: Locale) -> &'static str {
        match (locale, cmd) {
            (Locale::En, SafeCmd::Search) => "Searching doesn't feel like a good idea right now.",
            (Locale::En, SafeCmd::Wait) => "Waiting doesn't feel like a good idea right now.",
            (Locale::Uk, SafeCmd::Search) => "Шукати зараз видається не найкращою думкою.",
            (Locale::Uk, SafeCmd::Wait) => "Чекати зараз видається не найкращою думкою.",
        }
    }
}
