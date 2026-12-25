//! The lines of a monster's other items (card U3): C muse.c `use_misc`,
//! `mloot_container`, `you_aggravate`; its cures of stoning and sliming
//! (`mon_consume_unstone`, `muse_unslime`) are in `misc/cures.rs`, the lines
//! of lycanthropes (W1) in `misc/were.rs`.

mod cures;
mod were;

use nethacked_types::Locale;

use crate::grammar::{an, s_suffix, vtense};
use crate::monnam::{mon_nam, monnam_cap, some_monnam_cap, MonsterView};
use crate::{capitalize_first, Messages};

impl Messages {
    /// C use_misc (muse.c:2413): "The gnome rises up, through the ceiling!"
    pub fn mon_rises_through(mon: &MonsterView, ceiling: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} rises up, through the {ceiling}!"),
            Locale::Uk => format!("{who} здіймається вгору, крізь {ceiling}!"),
        }
    }

    /// C use_misc (muse.c:2425): "The gnome looks uneasy."
    pub fn mon_looks_uneasy(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} looks uneasy."),
            Locale::Uk => format!("{who} виглядає стривожено."),
        }
    }

    /// C use_misc (muse.c:2433): "The gnome seems more experienced."
    pub fn mon_more_experienced(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} seems more experienced."),
            Locale::Uk => format!("{who} здається досвідченішим."),
        }
    }

    /// C use_misc (muse.c:2454): "The gnome's body takes on a strange
    /// transparency."; `before` is the monster as seen before the change
    /// (C's `nambuf`).
    pub fn body_takes_transparency(before: &MonsterView, hallu: bool, locale: Locale) -> String {
        let nambuf = mon_nam(before, locale);
        match locale {
            Locale::En => format!(
                "{} body takes on a {} transparency.",
                capitalize_first(&s_suffix(&nambuf)),
                if hallu { "normal" } else { "strange" }
            ),
            Locale::Uk => format!(
                "Тіло {nambuf} набуває {} прозорості.",
                if hallu {
                    "звичайної"
                } else {
                    "дивної"
                }
            ),
        }
    }

    /// C use_misc (muse.c:2466): "The gnome briefly seems to be transparent."
    pub fn briefly_transparent(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} briefly seems to be transparent."),
            Locale::Uk => format!("{who} на мить здається прозорим."),
        }
    }

    /// C use_misc (muse.c:2474): "The gnome suddenly appears!"
    pub fn mon_suddenly_appears(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} suddenly appears!"),
            Locale::Uk => format!("{who} раптом з'являється!"),
        }
    }

    /// C use_misc (muse.c:2514): "The gnome suddenly mutates!"
    pub fn mon_suddenly_mutates(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} suddenly mutates!"),
            Locale::Uk => format!("{who} раптом мутує!"),
        }
    }

    /// C use_misc (muse.c:2525): "The gnome deliberately jumps onto a
    /// polymorph trap!"; `verb` is `locomotion(ptr, "jump")` (see
    /// [`Self::jump_verb`]), `trap` the trap's name, `None` for one not seen.
    pub fn jumps_onto_trap(
        mon: &MonsterView,
        verb: &str,
        trap: Option<&str>,
        locale: Locale,
    ) -> String {
        let who = some_monnam_cap(mon, locale);
        match locale {
            Locale::En => format!(
                "{who} deliberately {} onto a {}!",
                vtense(None, verb),
                trap.unwrap_or("hidden trap")
            ),
            Locale::Uk => format!(
                "{who} навмисно {verb} на {}!",
                trap.unwrap_or("приховану пастку")
            ),
        }
    }

    /// The `def` of C's `locomotion(ptr, "jump")` in `use_misc`.
    pub fn jump_verb(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "jump",
            Locale::Uk => "стрибає",
        }
    }

    /// C use_misc (muse.c:2572): "The gnome flicks a bullwhip towards your
    /// hand!"; `hands` for a two-handed weapon.
    pub fn flicks_bullwhip(
        mon: &MonsterView,
        (hand, hands): (&str, bool),
        locale: Locale,
    ) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} flicks a bullwhip towards your {hand}!"),
            Locale::Uk => format!("{who} шмагає батогом до вашої {}!", hand_uk(hands)),
        }
    }

    /// C use_misc (muse.c:2575, :2578): "The bullwhip fails to wrap around
    /// the heavy iron ball.", "A whip wraps around the long sword you're
    /// wielding!"; `seen` is C's `vismon` (`The_whip`).
    pub fn whip_wraps(seen: bool, weapon: &str, fails: bool, locale: Locale) -> String {
        let whip = match (locale, seen) {
            (Locale::En, true) => "The bullwhip",
            (Locale::En, false) => "A whip",
            (Locale::Uk, true) => "Батіг",
            (Locale::Uk, false) => "Якийсь батіг",
        };
        match (locale, fails) {
            (Locale::En, true) => format!("{whip} fails to wrap around {weapon}."),
            (Locale::En, false) => format!("{whip} wraps around {weapon} you're wielding!"),
            (Locale::Uk, true) => format!("{whip} не може обвитися навколо: {weapon}."),
            (Locale::Uk, false) => format!("{whip} обвивається навколо вашої зброї: {weapon}!"),
        }
    }

    /// C use_misc (muse.c:2581): "It is welded to your hand."; the mark is
    /// '!' when the curse was not known.
    pub fn whip_welded(
        plural: bool,
        (hand, hands): (&str, bool),
        bknown: bool,
        locale: Locale,
    ) -> String {
        let mark = if bknown { '.' } else { '!' };
        match locale {
            Locale::En => format!(
                "{} welded to your {hand}{mark}",
                if plural { "They are" } else { "It is" }
            ),
            Locale::Uk => format!("Воно прикипіло до вашої {}{mark}", hand_uk(hands)),
        }
    }

    /// C use_misc (muse.c:2588): "The whip slips free."
    pub fn whip_slips_free(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The whip slips free.",
            Locale::Uk => "Батіг зісковзує.",
        }
    }

    /// C use_misc (muse.c:2600): "The gnome yanks the long sword from your
    /// hand!"
    pub fn whip_yanks_from(
        mon: &MonsterView,
        weapon: &str,
        (hand, hands): (&str, bool),
        locale: Locale,
    ) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} yanks {weapon} from your {hand}!"),
            Locale::Uk => format!("{who} висмикує з вашої {}: {weapon}!", hand_uk(hands)),
        }
    }

    /// C use_misc (muse.c:2605): "The gnome yanks the long sword to the
    /// floor!"
    pub fn whip_yanks_to(mon: &MonsterView, weapon: &str, surface: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} yanks {weapon} to the {surface}!"),
            Locale::Uk => format!("{who} збиває на {surface}: {weapon}!"),
        }
    }

    /// C use_misc (muse.c:2610): "The gnome snatches the long sword!"
    pub fn whip_snatches(mon: &MonsterView, weapon: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} snatches {weapon}!"),
            Locale::Uk => format!("{who} вихоплює: {weapon}!"),
        }
    }

    /// C you_aggravate (muse.c:2633): "For some reason, the gnome's presence
    /// is known to you."; `noit` is C's `noit_mon_nam`.
    pub fn presence_known(noit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "For some reason, {} presence is known to you.",
                s_suffix(noit)
            ),
            Locale::Uk => format!("Чомусь ви знаєте, де {noit}."),
        }
    }

    /// C you_aggravate (muse.c:2641): "You feel aggravated at the gnome.";
    /// `you_feel` is the opening of C's `You_feel`.
    pub fn aggravated_at(you_feel: &str, noit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you_feel} aggravated at {noit}."),
            Locale::Uk => format!("{you_feel} роздратування на {noit}."),
        }
    }

    /// C you_aggravate (muse.c:2645): the nomovemsg of a hero it wakes.
    pub fn aggravated_jolted(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Aggravated, you are jolted into full consciousness.",
            Locale::Uk => "Роздратування струшує вас, і ви повністю приходите до тями.",
        }
    }

    /// C mloot_container (muse.c:2346): "The gnome rummages through a sack.";
    /// `container` is its `xname` (C `an()` puts the article).
    pub fn rummages_through(mon: &MonsterView, container: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} rummages through {}.", an(container)),
            Locale::Uk => format!("{who} нишпорить у: {container}."),
        }
    }

    /// C mloot_container (muse.c:2348): "The gnome removes a dagger from a
    /// sack."; `container` as in [`Self::rummages_through`].
    pub fn removes_from(mon: &MonsterView, obj: &str, container: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} removes {obj} from {}.", an(container)),
            Locale::Uk => format!("{who} дістає {obj} з: {container}."),
        }
    }

    /// C mloot_container (muse.c:2351): "He removes a dagger."; `pronoun` is
    /// C's `mhe(mon)`.
    pub fn pronoun_removes(pronoun: &str, obj: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} removes {obj}.", capitalize_first(pronoun)),
            Locale::Uk => format!("{} дістає {obj}.", capitalize_first(pronoun)),
        }
    }
}

/// C `body_part(HAND)` of the hero, `makeplural` for a two-hander.
fn hand_uk(hands: bool) -> &'static str {
    if hands {
        "рук"
    } else {
        "руки"
    }
}
