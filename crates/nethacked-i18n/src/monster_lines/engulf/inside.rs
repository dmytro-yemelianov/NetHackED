//! The lines of the hero inside an engulfer or held (card E2): her own
//! commands there (C detect.c `dosearch0`, hack.c `pickup_checks`, do.c
//! `drop`, `u_stuck_cannot_go`, `engulfer_digests_food`, dothrow.c
//! `throw_gold`, `thitmonst`, pray.c `at_your_feet`, zap.c `makewish`, trap.c
//! `float_up`, `float_down`, steal.c `mpickobj`, detect.c `monster_detect`,
//! invent.c `look_here`) and mon.c `corpse_chance`'s gas spore inside one.

use nethacked_types::Locale;

use crate::grammar::{cap_the, s_suffix, vtense};
use crate::monnam::{mon_nam, monnam_cap, MonsterView};
use crate::objnam::{tobjnam, ObjView, Whose};
use crate::{capitalize_first, Messages};

/// How the hero is kept: C's "being held" (`!u.uswallow`), "swallowed"
/// (`digests`) or "engulfed".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    Held,
    Swallowed,
    Engulfed,
}

/// What C adds to the engulfer's name for its inside: `mbodypart(STOMACH)`,
/// "stomach" or "interior" (do.c:744, pray.c:794, invent.c:4140), " entrails"
/// (dothrow.c:2676, 2297), " currents" (dothrow.c:2297), or nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inside {
    Bare,
    Stomach,
    Interior,
    Entrails,
    Currents,
}

impl Messages {
    /// The engulfer and its inside: "the purple worm's stomach", "the fog
    /// cloud's currents", "the dust vortex".
    pub fn engulfer_inside(mon: &MonsterView, inside: Inside, locale: Locale) -> String {
        let name = mon_nam(mon, locale);
        match (locale, inside) {
            (_, Inside::Bare) => name,
            (Locale::En, Inside::Stomach) => format!("{} stomach", s_suffix(&name)),
            (Locale::En, Inside::Interior) => format!("{} interior", s_suffix(&name)),
            (Locale::En, Inside::Entrails) => format!("{} entrails", s_suffix(&name)),
            (Locale::En, Inside::Currents) => format!("{} currents", s_suffix(&name)),
            (Locale::Uk, Inside::Stomach) => format!("шлунок ({name})"),
            (Locale::Uk, Inside::Interior) => format!("нутро ({name})"),
            (Locale::Uk, Inside::Entrails) => format!("нутрощі ({name})"),
            (Locale::Uk, Inside::Currents) => format!("вихори ({name})"),
        }
    }

    /// C `dosearch0` (detect.c:2024): a swallowed hero searches. The double
    /// space is C's.
    pub fn looking_for_the_exit(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "What are you looking for?  The exit?",
            Locale::Uk => "Що ви шукаєте?  Вихід?",
        }
    }

    /// C `pickup_checks` (hack.c:3796): an empty engulfer that digests.
    pub fn pick_up_tongue(mon: &MonsterView, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You pick up {} tongue.", s_suffix(&mon_nam(mon, locale))),
            Locale::Uk => format!("Ви підбираєте язик ({}).", mon_nam(mon, locale)),
        }
    }

    /// C `pickup_checks` (hack.c:3797).
    pub fn tongue_is_slimy(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "But it's kind of slimy, so you drop it.",
            Locale::Uk => "Але він якийсь слизький, тож ви його кидаєте.",
        }
    }

    /// C `pickup_checks` (hack.c:3799): an empty engulfer.
    pub fn nothing_in_here_to_pick_up(blind: bool, locale: Locale) -> &'static str {
        match (locale, blind) {
            (Locale::En, true) => "You don't feel anything in here to pick up.",
            (Locale::En, false) => "You don't see anything in here to pick up.",
            (Locale::Uk, true) => "Ви не намацуєте тут нічого, що можна підібрати.",
            (Locale::Uk, false) => "Ви не бачите тут нічого, що можна підібрати.",
        }
    }

    /// C `pickup_object` and `query_objlist` (pickup.c:1824, 1186): what the
    /// engulfer wears, out of reach from inside; `what` is `ysimple_name`.
    pub fn cant_pick_up(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You can't pick {what} up."),
            Locale::Uk => format!("Ви не можете підібрати {what}."),
        }
    }

    /// C `drop` (do.c:750): `into` is [`Messages::engulfer_inside`].
    pub fn drop_into(what: &str, into: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You drop {what} into {into}."),
            Locale::Uk => format!("Ви кидаєте {what} у {into}."),
        }
    }

    /// C `throw_gold` (dothrow.c:2677).
    pub fn gold_disappears_into(into: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The gold disappears into {into}."),
            Locale::Uk => format!("Золото зникає в {into}."),
        }
    }

    /// C `thitmonst` (dothrow.c:2298): "The dagger vanishes into the purple
    /// worm's entrails."
    pub fn vanishes_into(o: &ObjView, whose: Whose, into: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} into {into}.", tobjnam(o, whose, Some("vanish"), locale)),
            Locale::Uk => format!("{} зникає в {into}.", tobjnam(o, whose, None, locale)),
        }
    }

    /// C `makewish`'s `oops_msg` inside an engulfer (zap.c:6408); `it` is
    /// `aobjnam`'s. The double space is C's.
    pub fn wish_out_of_reach(it: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Oops!  {} out of your reach!", cap_the(it)),
            Locale::Uk => format!("Ой!  {} поза вашою досяжністю!", capitalize_first(it)),
        }
    }

    /// C `at_your_feet` (pray.c:794): `what` is the gift, `None` for
    /// "Something".
    pub fn drops_into(what: Option<&str>, into: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let what = capitalize_first(what.unwrap_or("something"));
                format!("{what} {} into {into}.", vtense(Some(&what), "drop"))
            }
            Locale::Uk => {
                let what = capitalize_first(what.unwrap_or("щось"));
                format!("{what} падає в {into}.")
            }
        }
    }

    /// C `u_stuck_cannot_go` (do.c:1114).
    pub fn stuck_cannot_go(kept: Kept, up: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let how = match kept {
                    Kept::Held => "being held",
                    Kept::Swallowed => "swallowed",
                    Kept::Engulfed => "engulfed",
                };
                let way = if up { "up" } else { "down" };
                format!("You are {how}, and cannot go {way}.")
            }
            Locale::Uk => {
                let how = match kept {
                    Kept::Held => "вас тримають",
                    Kept::Swallowed => "вас проковтнули",
                    Kept::Engulfed => "вас поглинули",
                };
                let way = if up { "вгору" } else { "вниз" };
                capitalize_first(&format!("{how}, і ви не можете піти {way}."))
            }
        }
    }

    /// C `u_stuck_cannot_go` (do.c:1123): a hero who holds lets go.
    pub fn you_release(mon: &MonsterView, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You release {}.", mon_nam(mon, locale)),
            Locale::Uk => format!("Ви відпускаєте {}.", mon_nam(mon, locale)),
        }
    }

    /// C `float_up` (trap.c:3980): `surface` is C `surface()`, "maw".
    pub fn float_away_from(surface: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You float away from the {surface}."),
            Locale::Uk => {
                let from = match surface {
                    "maw" => "пащі",
                    "husk" => "оболонки",
                    _ => "нічого",
                };
                format!("Ви спливаєте від {from}.")
            }
        }
    }

    /// C `float_up` (trap.c:3982).
    pub fn spiral_up_into(mon: &MonsterView, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You spiral up into {}.", mon_nam(mon, locale)),
            Locale::Uk => format!("Ви по спіралі здіймаєтеся в {}.", mon_nam(mon, locale)),
        }
    }

    /// C `float_down` (trap.c:4067).
    pub fn float_down_still(kept: Kept, locale: Locale) -> &'static str {
        match (locale, kept) {
            (Locale::En, Kept::Swallowed) => "You float down, but you are still swallowed.",
            (Locale::En, _) => "You float down, but you are still engulfed.",
            (Locale::Uk, Kept::Swallowed) => "Ви опускаєтеся, але вас досі проковтнуто.",
            (Locale::Uk, _) => "Ви опускаєтеся, але вас досі поглинуто.",
        }
    }

    /// C `float_down` (trap.c:4089): the hero held a monster.
    pub fn cannot_maintain_hold(mon: &MonsterView, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "You aren't able to maintain your hold on {}.",
                mon_nam(mon, locale)
            ),
            Locale::Uk => format!("Ви не можете втримати {}.", mon_nam(mon, locale)),
        }
    }

    /// C `float_down` (trap.c:4092): a monster held the hero.
    pub fn startled_lets_go(mon: &MonsterView, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Startled, {} can no longer hold you!", mon_nam(mon, locale)),
            Locale::Uk => format!(
                "Злякавшись, {} більше не може вас тримати!",
                mon_nam(mon, locale)
            ),
        }
    }

    /// C `mpickobj` (steal.c:650): a light the engulfer takes in.
    pub fn goes_out(o: &ObjView, whose: Whose, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} out.", tobjnam(o, whose, Some("go"), locale)),
            Locale::Uk => format!("{} гасне.", tobjnam(o, whose, None, locale)),
        }
    }

    /// C `engulfer_digests_food` (do.c:870).
    pub fn instantly_digested(o: &ObjView, whose: Whose, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} instantly digested!",
                tobjnam(o, whose, Some("are"), locale)
            ),
            Locale::Uk => format!("{} миттєво перетравлено!", tobjnam(o, whose, None, locale)),
        }
    }

    /// C `monster_detect` (detect.c:844).
    pub fn sense_presence_of_monsters(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You sense the presence of monsters.",
            Locale::Uk => "Ви відчуваєте присутність монстрів.",
        }
    }

    /// C `corpse_chance` (mon.c:3213): a gas spore inside the hero;
    /// `part` is `body_part(STOMACH)`, the stomach or the interior.
    pub fn explosion_in_your(part: Inside, locale: Locale) -> &'static str {
        match (locale, part) {
            (Locale::En, Inside::Interior) => "There is an explosion in your interior!",
            (Locale::En, _) => "There is an explosion in your stomach!",
            (Locale::Uk, Inside::Interior) => "У вашому нутрі стається вибух!",
            (Locale::Uk, _) => "У вашому шлунку стається вибух!",
        }
    }

    /// C `corpse_chance` (mon.c:3219): `you` is `You_hear`'s opening.
    pub fn hear_an_explosion(you: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you} an explosion."),
            Locale::Uk => format!("{you} вибух."),
        }
    }

    /// C `corpse_chance` (mon.c:3225).
    pub fn rips_open(mon: &MonsterView, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} rips open!", monnam_cap(mon, locale)),
            Locale::Uk => format!("{} розривається!", monnam_cap(mon, locale)),
        }
    }

    /// C `corpse_chance` (mon.c:3227).
    pub fn seems_to_have_indigestion(mon: &MonsterView, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} seems to have indigestion.", monnam_cap(mon, locale)),
            Locale::Uk => format!("{}, схоже, має розлад травлення.", monnam_cap(mon, locale)),
        }
    }

    /// C `look_here` (invent.c:4143): `into` is the engulfer's stomach.
    pub fn look_around_inside(blind: bool, into: &str, locale: Locale) -> String {
        match (locale, blind) {
            (Locale::En, true) => format!("You try to feel what is lying in {into}."),
            (Locale::En, false) => format!("You look around to see what is lying in {into}."),
            (Locale::Uk, true) => format!("Ви намагаєтеся намацати, що лежить у {into}."),
            (Locale::Uk, false) => format!("Ви роззираєтеся, щоб побачити, що лежить у {into}."),
        }
    }

    /// C `look_here`'s title of the engulfer's belongings (invent.c:4140,
    /// 4153-4155): "Contents of the purple worm's stomach:", blind "You
    /// feel:".
    pub fn engulfer_contents(into: &str, blind: bool, locale: Locale) -> String {
        match (locale, blind) {
            (Locale::En, true) => "You feel:".into(),
            (Locale::En, false) => format!("Contents of {into}:"),
            (Locale::Uk, true) => "Ви намацуєте:".into(),
            (Locale::Uk, false) => format!("Вміст: {into}:"),
        }
    }

    /// C `query_objlist`'s heading of the swallowed hero (pickup.c:1148).
    pub fn swallowed_creatures(digests: bool, locale: Locale) -> &'static str {
        match (locale, digests) {
            (Locale::En, true) => "Swallowed Creatures",
            (Locale::En, false) => "Engulfed Creatures",
            (Locale::Uk, true) => "Проковтнуті істоти",
            (Locale::Uk, false) => "Поглинуті істоти",
        }
    }
}
