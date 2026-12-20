//! The lines of a monster that cures its stoning or its sliming (card U3):
//! C muse.c `mon_consume_unstone` and `muse_unslime`.

use nethacked_types::Locale;

use crate::grammar::{s_suffix, vtense};
use crate::monnam::{mon_nam, monnam_cap, monverbself, pronoun_gender, MonsterView};
use crate::{capitalize_first, Messages};

impl Messages {
    /// C mon_consume_unstone (muse.c:2928): "The gnome eats a lizard
    /// corpse."; a potion is quaffed, a tin opened, a corpse eaten.
    pub fn mon_consumes(
        mon: &MonsterView,
        potion: bool,
        tin: bool,
        obj: &str,
        locale: Locale,
    ) -> String {
        let who = monnam_cap(mon, locale);
        let verb = match (locale, potion, tin) {
            (Locale::En, true, _) => "quaffs",
            (Locale::En, false, true) => "opens and eats the contents of",
            (Locale::En, false, false) => "eats",
            (Locale::Uk, true, _) => "випиває",
            (Locale::Uk, false, true) => "відкриває і з'їдає вміст:",
            (Locale::Uk, false, false) => "з'їдає",
        };
        format!("{who} {verb} {obj}.")
    }

    /// C mon_consume_unstone (muse.c:2935): "You hear drinking."; `you_hear`
    /// is the opening of C's `You_hear`.
    pub fn hear_drinking(you_hear: &str, potion: bool, locale: Locale) -> String {
        let what = match (locale, potion) {
            (Locale::En, true) => "drinking",
            (Locale::En, false) => "chewing",
            (Locale::Uk, true) => "як хтось п'є",
            (Locale::Uk, false) => "як хтось жує",
        };
        format!("{you_hear} {what}.")
    }

    /// C mon_consume_unstone (muse.c:2944): "The gnome has a very bad case
    /// of stomach acid."
    pub fn stomach_acid(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} has a very bad case of stomach acid."),
            Locale::Uk => format!("{who} страждає від жахливої печії."),
        }
    }

    /// C mon_consume_unstone (muse.c:2946): "The gnome dies!"
    pub fn mon_dies_of_it(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} dies!"),
            Locale::Uk => format!("{who} помирає!"),
        }
    }

    /// C mon_consume_unstone (muse.c:2959, :2962): "The gnome seems
    /// limber!", or the hallucinated "What a pity - the gnome just ruined a
    /// future piece of art!"
    pub fn mon_limber(mon: &MonsterView, hallu: bool, locale: Locale) -> String {
        match (locale, hallu) {
            (Locale::En, true) => format!(
                "What a pity - {} just ruined a future piece of art!",
                mon_nam(mon, locale)
            ),
            (Locale::En, false) => format!("{} seems limber!", monnam_cap(mon, locale)),
            (Locale::Uk, true) => format!(
                "Як шкода - {} щойно зіпсував майбутній витвір мистецтва!",
                mon_nam(mon, locale)
            ),
            (Locale::Uk, false) => format!("{} знову гнучкий!", monnam_cap(mon, locale)),
        }
    }

    /// C mon_consume_unstone (muse.c:2968): "The gnome seems steadier now."
    pub fn mon_steadier(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} seems steadier now."),
            Locale::Uk => format!("{who} тепер тримається впевненіше."),
        }
    }

    /// C muse_unslime (muse.c:3115): "The gnome starts turning green.";
    /// `ooze` when `green_mon`.
    // not modelled: hcolor's hallucinated colour (display RNG, M8)
    pub fn starts_turning(mon: &MonsterView, ooze: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, ooze) {
            (Locale::En, true) => format!("{who} starts turning into ooze."),
            (Locale::En, false) => format!("{who} starts turning green."),
            (Locale::Uk, true) => format!("{who} починає перетворюватися на слиз."),
            (Locale::Uk, false) => format!("{who} починає зеленіти."),
        }
    }

    /// C muse_unslime (muse.c:3125): "The gnome triggers the fire trap!";
    /// `seen` is the trap's `tseen` ("the", else "a").
    pub fn triggers_fire_trap(mon: &MonsterView, seen: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!(
                "{who} triggers {} fire trap!",
                if seen { "the" } else { "a" }
            ),
            Locale::Uk => format!("{who} запускає вогняну пастку!"),
        }
    }

    /// C muse_unslime (muse.c:3135): "The gnome moves onto a fire trap!";
    /// `verb` is `locomotion(ptr, "move")` (see [`Self::move_verb`]), `over`
    /// for a floater.
    pub fn moves_onto_fire_trap(
        mon: &MonsterView,
        verb: &str,
        over: bool,
        seen: bool,
        locale: Locale,
    ) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!(
                "{who} {} {} {} fire trap!",
                vtense(None, verb),
                if over { "over" } else { "onto" },
                if seen { "the" } else { "a" }
            ),
            Locale::Uk => format!(
                "{who} {verb} {} вогняну пастку!",
                if over { "над" } else { "на" }
            ),
        }
    }

    /// The `def` of C's `locomotion(ptr, "move")` in `muse_unslime`.
    pub fn move_verb(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "move",
            Locale::Uk => "рухається",
        }
    }

    /// C muse_unslime (muse.c:3144): C's `monverbself(mon, Monnam(mon),
    /// "breath", "fire on")`, "The red dragon breaths fire on itself."
    pub fn breathes_fire_on_itself(mon: &MonsterView, locale: Locale) -> String {
        let (who, sex) = (monnam_cap(mon, locale), pronoun_gender(mon, false));
        match locale {
            Locale::En => format!("{}.", monverbself(&who, "breath", Some("fire on"), sex)),
            Locale::Uk => format!("{who} дихає вогнем на {}.", sex.himself(locale)),
        }
    }

    /// C muse_unslime (muse.c:3154): "Oh, what a pretty fire!"
    pub fn pretty_fire(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Oh, what a pretty fire!",
            Locale::Uk => "О, яке гарне полум'я!",
        }
    }

    /// C muse_unslime (muse.c:3186): "The gnome ignites a potion."
    pub fn mon_ignites(mon: &MonsterView, obj: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} ignites {obj}."),
            Locale::Uk => format!("{who} підпалює {obj}."),
        }
    }

    /// C muse_unslime (muse.c:3194): "He quaffs a burning potion"; `who` is
    /// C's `upstart(mhe(mon))` or `Monnam(mon)`. C's line has no stop.
    pub fn quaffs_burning(who: &str, obj: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        match locale {
            Locale::En => format!("{who} quaffs a burning {obj}"),
            Locale::Uk => format!("{who} випиває палаюче: {obj}"),
        }
    }

    /// C muse_unslime (muse.c:3221): "The gnome is killed by the fire!"
    pub fn killed_by_the_fire(mon: &MonsterView, nonliving: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, nonliving) {
            (Locale::En, true) => format!("{who} is destroyed by the fire!"),
            (Locale::En, false) => format!("{who} is killed by the fire!"),
            (Locale::Uk, true) => format!("{who} знищено вогнем!"),
            (Locale::Uk, false) => format!("{who} гине у вогні!"),
        }
    }

    /// C muse_unslime (muse.c:3229): "The gnome is burned!"; `exclam` is C's
    /// `exclam(dmg)`.
    pub fn mon_is_burned(mon: &MonsterView, exclam: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} is burned{exclam}"),
            Locale::Uk => format!("{who} обпікається{exclam}"),
        }
    }

    /// C muse_unslime (muse.c:3234): "The gnome's slime is burned away!"
    pub fn mon_slime_burned_away(mon: &MonsterView, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} slime is burned away!",
                s_suffix(&monnam_cap(mon, locale))
            ),
            Locale::Uk => format!("Слиз на {} вигоряє!", mon_nam(mon, locale)),
        }
    }
}
