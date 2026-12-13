//! What a monster does in its turn (C monmove.c, mon.c, dig.c): the doors,
//! the digging, the webs and the boulders after its step (T1).

use nethacked_types::Locale;

use crate::monnam::{monnam_cap, y_monnam, y_monnam_cap, MonsterView};
use crate::{capitalize_first, Messages};

/// How the hero learns of a thing: C `You_see`, `You_hear`, `You_feel`
/// (pline.c).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sense {
    See,
    Hear,
    Feel,
}

/// What a monster does to a door it stands in (C `postmov`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorChange {
    /// It unlocks a locked door and opens it.
    Unlocks,
    /// It opens a closed door.
    Opens,
    /// It breaks the door.
    Smashes,
}

/// What the hero feels of a draft (C `draft_message`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Draft {
    /// A door was eaten: "an unexpected draft".
    Unexpected,
    /// A hallucinating hero: "like you are 1-A" or, when an attribute is
    /// below 6, "4-F".
    Conscript { unfit: bool },
    /// A secret corridor opened: "a draft".
    Plain,
    /// A hallucinating hero: C's `draft_reaction[i]`, 0 to 3.
    Reaction(usize),
}

impl Messages {
    /// The opening of C `You_see`, `You_hear` and `You_feel`: "You dream
    /// that you hear" for an unconscious hero, "You sense" for a blind one
    /// who is told what she sees.
    // C: pline.c You_see, You_hear, You_feel
    pub fn you_sense(sense: Sense, dreams: bool, blind: bool, locale: Locale) -> &'static str {
        match (locale, sense, dreams, blind) {
            (Locale::En, Sense::See, true, _) => "You dream that you see",
            (Locale::En, Sense::See, false, true) => "You sense",
            (Locale::En, Sense::See, false, false) => "You see",
            (Locale::En, Sense::Hear, true, _) => "You dream that you hear",
            (Locale::En, Sense::Hear, false, _) => "You hear",
            (Locale::En, Sense::Feel, true, _) => "You dream that you feel",
            (Locale::En, Sense::Feel, false, _) => "You feel",
            (Locale::Uk, Sense::See, true, _) => "Вам сниться, що ви бачите",
            (Locale::Uk, Sense::See, false, true) => "Ви відчуваєте",
            (Locale::Uk, Sense::See, false, false) => "Ви бачите",
            (Locale::Uk, Sense::Hear, true, _) => "Вам сниться, що ви чуєте",
            (Locale::Uk, Sense::Hear, false, _) => "Ви чуєте",
            (Locale::Uk, Sense::Feel, true, _) => "Вам сниться, що ви відчуваєте",
            (Locale::Uk, Sense::Feel, false, _) => "Ви відчуваєте",
        }
    }

    /// C `mb_trapped` (monmove.c:58).
    pub fn door_explodes(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "KABOOM!!  You see a door explode.",
            Locale::Uk => "БАБАХ!!  Ви бачите, як вибухають двері.",
        }
    }

    /// C `mb_trapped` (monmove.c:60): a "distant" explosion farther than
    /// seven squares, else a "nearby" one. `you` is [`Messages::you_sense`].
    pub fn door_explosion_heard(you: &str, distant: bool, locale: Locale) -> String {
        match (locale, distant) {
            (Locale::En, true) => format!("{you} a distant explosion."),
            (Locale::En, false) => format!("{you} a nearby explosion."),
            (Locale::Uk, true) => format!("{you} далекий вибух."),
            (Locale::Uk, false) => format!("{you} близький вибух."),
        }
    }

    /// C `m_break_boulder` (monmove.c:152): a priest "mutters a prayer",
    /// anyone else "an incantation".
    pub fn mon_mutters(mon: &MonsterView, prayer: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, prayer) {
            (Locale::En, true) => format!("{who} mutters a prayer."),
            (Locale::En, false) => format!("{who} mutters an incantation."),
            (Locale::Uk, true) => format!("{who} бурмоче молитву."),
            (Locale::Uk, false) => format!("{who} бурмоче закляття."),
        }
    }

    /// C `m_break_boulder` (monmove.c:160).
    pub fn boulder_falls_apart(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The boulder falls apart.",
            Locale::Uk => "Валун розсипається.",
        }
    }

    /// C `maybe_spin_web` (monmove.c:1286): "Something spins a web." for a
    /// spinner the hero does not spot.
    pub fn spins_a_web(mon: Option<&MonsterView>, locale: Locale) -> String {
        let who = match (mon, locale) {
            (Some(view), _) => capitalize_first(&y_monnam(view, locale)),
            (None, Locale::En) => "Something".to_string(),
            (None, Locale::Uk) => "Щось".to_string(),
        };
        match locale {
            Locale::En => format!("{who} spins a web."),
            Locale::Uk => format!("{who} плете павутину."),
        }
    }

    /// C `postmov` (monmove.c:1551): a fog cloud or a light "flows" under
    /// the door, anything else amorphous "oozes".
    pub fn mon_under_the_door(mon: &MonsterView, flows: bool, locale: Locale) -> String {
        let who = y_monnam_cap(mon, locale);
        match (locale, flows) {
            (Locale::En, true) => format!("{who} flows under the door."),
            (Locale::En, false) => format!("{who} oozes under the door."),
            (Locale::Uk, true) => format!("{who} протікає під дверима."),
            (Locale::Uk, false) => format!("{who} просочується під дверима."),
        }
    }

    /// C `postmov` (monmove.c:1567, 1585, 1609): the hero sees the monster
    /// at the door.
    pub fn mon_at_door(mon: &MonsterView, change: DoorChange, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let what = match (locale, change) {
            (Locale::En, DoorChange::Unlocks) => "unlocks and opens a door",
            (Locale::En, DoorChange::Opens) => "opens a door",
            (Locale::En, DoorChange::Smashes) => "smashes down a door",
            (Locale::Uk, DoorChange::Unlocks) => "відмикає й відчиняє двері",
            (Locale::Uk, DoorChange::Opens) => "відчиняє двері",
            (Locale::Uk, DoorChange::Smashes) => "вибиває двері",
        };
        format!("{who} {what}.")
    }

    /// C `postmov` (monmove.c:1570-1614): the hero sees the door but not the
    /// monster, or only hears it. `you` is [`Messages::you_sense`].
    pub fn door_changes(you: &str, change: DoorChange, locale: Locale) -> String {
        match (locale, change) {
            (Locale::En, DoorChange::Unlocks) => format!("{you} a door unlock and open."),
            (Locale::En, DoorChange::Opens) => format!("{you} a door open."),
            (Locale::En, DoorChange::Smashes) => format!("{you} a door crash open."),
            (Locale::Uk, DoorChange::Unlocks) => {
                format!("{you}, як двері відмикаються й відчиняються.")
            }
            (Locale::Uk, DoorChange::Opens) => format!("{you}, як двері відчиняються."),
            (Locale::Uk, DoorChange::Smashes) => format!("{you}, як двері з тріском вилітають."),
        }
    }

    /// C `mdig_tunnel` (dig.c:1470). `you` is [`Messages::you_sense`].
    pub fn crashing_rock(you: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you} crashing rock."),
            Locale::Uk => format!("{you} гуркіт каміння."),
        }
    }

    /// C `draft_message` (dig.c:1515-1541). `you` is [`Messages::you_sense`]
    /// of [`Sense::Feel`].
    pub fn draft(you: &str, draft: Draft, locale: Locale) -> String {
        const EN: [&str; 4] = ["enlisting", "marching", "protesting", "fleeing"];
        const UK: [&str; 4] = [
            "записуєтеся до війська",
            "марширувате",
            "протестуєте",
            "тікаєте",
        ];
        let class = |unfit: bool| if unfit { "4-F" } else { "1-A" };
        match (locale, draft) {
            (Locale::En, Draft::Unexpected) => format!("{you} an unexpected draft."),
            (Locale::En, Draft::Conscript { unfit }) => {
                format!("{you} like you are {}.", class(unfit))
            }
            (Locale::En, Draft::Plain) => format!("{you} a draft."),
            (Locale::En, Draft::Reaction(i)) => format!("{you} like {}.", EN[i.min(3)]),
            (Locale::Uk, Draft::Unexpected) => format!("{you} несподіваний протяг."),
            (Locale::Uk, Draft::Conscript { unfit }) => {
                format!("{you}, ніби ви {}.", class(unfit))
            }
            (Locale::Uk, Draft::Plain) => format!("{you} протяг."),
            (Locale::Uk, Draft::Reaction(i)) => format!("{you}, ніби {}.", UK[i.min(3)]),
        }
    }
}
