//! Throwing and firing texts (C `dothrow.c`, `zap.c hit`/`miss`/`boomhit`,
//! `do.c canletgo`).

use nethacked_types::Locale;

use super::objnam::{doname, otense, xname, ObjName, WornPhrase};
use crate::{capitalize_first, makeplural, tn, Messages};

/// C `ordin(n)`: "st", "nd", "rd" or "th".
fn ordin(n: u32) -> &'static str {
    let dd = n % 10;
    if dd == 0 || dd > 3 || (n % 100) / 10 == 1 {
        "th"
    } else if dd == 1 {
        "st"
    } else if dd == 2 {
        "nd"
    } else {
        "rd"
    }
}

/// C `mon_nam`: "the straw golem" (a unique monster has no article).
pub fn mon_nam(name: &str, article: bool, locale: Locale) -> String {
    let n = tn(name, locale);
    if locale == Locale::En && article {
        format!("the {n}")
    } else {
        n
    }
}

/// C `Tobjnam(obj, verb)`: "The dagger slips".
fn tobjnam(o: ObjName<'_>, verb: &str, locale: Locale) -> String {
    let name = xname(o, locale);
    match locale {
        Locale::En => format!("The {name} {}", otense(o.quan, verb)),
        Locale::Uk => capitalize_first(&name),
    }
}

/// C `Doname2(obj)`: "A dagger".
fn doname2(o: ObjName<'_>, locale: Locale) -> String {
    capitalize_first(&doname(o, WornPhrase::None, locale))
}

/// C `mshot_xname(obj)`: "the 2nd arrow" within a volley, else the name.
fn mshot_xname(o: ObjName<'_>, shot: Option<u32>, locale: Locale) -> String {
    let name = xname(o, locale);
    match (shot, locale) {
        (Some(i), Locale::En) => format!("the {i}{} {name}", ordin(i)),
        (Some(i), Locale::Uk) => format!("{i}-й {name}"),
        (None, _) => name,
    }
}

/// C `The(str)`: "The dagger", keeping an existing "the ".
fn the(s: &str) -> String {
    if let Some(rest) = s.strip_prefix("the ") {
        format!("The {rest}")
    } else {
        format!("The {s}")
    }
}

impl Messages {
    /// C `throw_obj` (dothrow.c:245): "You throw 2 daggers.", "You shoot 3
    /// arrows."
    pub fn you_volley(shoot: bool, n: u32, o: ObjName<'_>, locale: Locale) -> String {
        let one = ObjName { quan: 1, ..o };
        let name = if n == 1 {
            xname(one, locale)
        } else {
            makeplural(&xname(one, locale))
        };
        match locale {
            Locale::En => {
                let verb = if shoot { "shoot" } else { "throw" };
                format!("You {verb} {n} {name}.")
            }
            Locale::Uk => {
                let verb = if shoot {
                    "стріляєте"
                } else {
                    "кидаєте"
                };
                format!("Ви {verb} {n} × {name}.")
            }
        }
    }

    /// C `throw_obj` (dothrow.c:129).
    pub fn too_heavy(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It's too heavy.",
            Locale::Uk => "Це надто важке.",
        }
    }

    /// C `throw_obj` (dothrow.c:141): "You throw the cockatrice corpse
    /// with your bare hands."
    pub fn throw_corpse_bare_handed(species: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You throw the {species} corpse with your bare hands."),
            Locale::Uk => format!("Ви кидаєте труп ({species}) голими руками."),
        }
    }

    /// C `ok_to_throw` (dothrow.c:303, 306).
    pub fn cannot_throw_form(hands: bool, locale: Locale) -> &'static str {
        match (locale, hands) {
            (Locale::En, false) => "You are physically incapable of throwing or shooting anything.",
            (Locale::En, true) => "You can't throw or shoot without hands.",
            (Locale::Uk, false) => "Ви фізично не здатні нічого кинути чи вистрілити.",
            (Locale::Uk, true) => "Без рук не можна ні кидати, ні стріляти.",
        }
    }

    /// C `check_capacity((char *) 0)` (hack.c:4405).
    pub fn too_much_stuff(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You can't do that while carrying so much stuff.",
            Locale::Uk => "Ви не можете цього зробити з такою ношею.",
        }
    }

    /// C `dofire` (dothrow.c:527).
    pub fn have_no_ammunition(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have no ammunition readied.",
            Locale::Uk => "У вас немає приготованих набоїв.",
        }
    }

    /// C `endmultishot` (dothrow.c:594): "You stop throwing after the 1st
    /// toss."
    pub fn stop_volley(firing: bool, i: u32, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let (doing, what) = if firing {
                    ("firing", "shot")
                } else {
                    ("throwing", "toss")
                };
                format!("You stop {doing} after the {i}{} {what}.", ordin(i))
            }
            Locale::Uk => format!("Ви зупиняєтеся після {i}-го пострілу."),
        }
    }

    /// C `canletgo` (do.c:669, 680): "You cannot throw something you are
    /// wearing.", "You cannot throw something welded to your hand."
    pub fn canletgo(verb: &str, welded_hands: Option<bool>, locale: Locale) -> String {
        match (locale, welded_hands) {
            (Locale::En, None) => format!("You cannot {verb} something you are wearing."),
            (Locale::En, Some(hands)) => {
                let hand = if hands { "hands" } else { "hand" };
                format!("You cannot {verb} something welded to your {hand}.")
            }
            (Locale::Uk, None) => "Ви не можете позбутися того, що носите.".into(),
            (Locale::Uk, Some(_)) => "Ви не можете позбутися того, що прикипіло до руки.".into(),
        }
    }

    /// C `throwit` (dothrow.c:1530, 1536): "The arrow misfires!", "The
    /// dagger slips as you throw it!"
    pub fn throw_slips(o: ObjName<'_>, misfire: bool, locale: Locale) -> String {
        match (locale, misfire) {
            (Locale::En, true) => format!("{}!", tobjnam(o, "misfire", locale)),
            (Locale::En, false) => format!("{} as you throw it!", tobjnam(o, "slip", locale)),
            (Locale::Uk, _) => format!("{} вислизає!", tobjnam(o, "", locale)),
        }
    }

    /// C `throwit` (dothrow.c:1555).
    pub fn little_stamina(o: ObjName<'_>, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "You have so little stamina, the {} drops from your grasp.",
                xname(o, locale)
            ),
            Locale::Uk => format!("Вам бракує сил, і {} випадає з рук.", xname(o, locale)),
        }
    }

    /// C `throwit` (dothrow.c:1643): "You aren't wielding a bow, so you
    /// throw your arrow by hand."
    pub fn throw_by_hand(launcher: &str, descr: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "You aren't wielding {}, so you throw your {descr} by hand.",
                crate::an(launcher)
            ),
            Locale::Uk => format!(
                "У вас немає в руках зброї ({launcher}), тож ви кидаєте {} рукою.",
                tn(descr, locale)
            ),
        }
    }

    /// C `throwit` (dothrow.c:1718, 1770): "The aklys returns to your
    /// hand!", "The boomerang fails to return!"
    pub fn missile_returns(o: ObjName<'_>, returned: bool, locale: Locale) -> String {
        match (locale, returned) {
            (Locale::En, true) => format!("{} to your hand!", tobjnam(o, "return", locale)),
            (Locale::En, false) => format!("{} to return!", tobjnam(o, "fail", locale)),
            (Locale::Uk, true) => format!("{} повертається до руки!", tobjnam(o, "", locale)),
            (Locale::Uk, false) => format!("{} не повертається!", tobjnam(o, "", locale)),
        }
    }

    /// C `throwit` (dothrow.c:1733, 1740): "The aklys returns back to you,
    /// landing at your feet.", "The aklys flies back toward you, hitting
    /// your arm!"
    pub fn missed_catch(o: ObjName<'_>, hits: bool, levitation: bool, locale: Locale) -> String {
        match (locale, hits) {
            (Locale::En, false) => {
                let at = if levitation { "beneath" } else { "at" };
                format!(
                    "{} back to you, landing {at} your feet.",
                    tobjnam(o, "return", locale)
                )
            }
            (Locale::En, true) => format!(
                "{} back toward you, hitting your arm!",
                tobjnam(o, "fly", locale)
            ),
            (Locale::Uk, false) => format!("{} падає вам під ноги.", tobjnam(o, "", locale)),
            (Locale::Uk, true) => format!("{} влучає вам у руку!", tobjnam(o, "", locale)),
        }
    }

    /// C `throwit` (dothrow.c:1585): "The aklys hits the ceiling and
    /// returns to your hand!"
    pub fn ceiling_returns(o: ObjName<'_>, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} the ceiling and returns to your hand!",
                tobjnam(o, "hit", locale)
            ),
            Locale::Uk => format!(
                "{} б'ється об стелю й повертається до руки!",
                tobjnam(o, "", locale)
            ),
        }
    }

    /// C `throwit` (dothrow.c:1800).
    pub fn splash_or_plop(splash: bool, locale: Locale) -> &'static str {
        match (locale, splash) {
            (Locale::En, true) => "Splash!",
            (Locale::En, false) => "Plop!",
            (Locale::Uk, true) => "Бризь!",
            (Locale::Uk, false) => "Бульк!",
        }
    }

    /// C `hit(mshot_xname(obj), mon, exclam(dmg))` (zap.c:3566): "The
    /// dagger hits the straw golem.", "The 1st arrow hits it!"
    pub fn missile_hits(
        o: ObjName<'_>,
        shot: Option<u32>,
        target: &str,
        force: &str,
        locale: Locale,
    ) -> String {
        let missile = mshot_xname(ObjName { quan: 1, ..o }, shot, locale);
        match locale {
            Locale::En => format!("{} hits {target}{force}", the(&missile)),
            Locale::Uk => format!("{} влучає в {target}{force}", capitalize_first(&missile)),
        }
    }

    /// C `tmiss` (dothrow.c:1961) and `miss` (zap.c:3573): "The arrow
    /// misses the straw golem."
    pub fn missile_misses(
        o: ObjName<'_>,
        shot: Option<u32>,
        target: &str,
        locale: Locale,
    ) -> String {
        let missile = mshot_xname(ObjName { quan: 1, ..o }, shot, locale);
        match locale {
            Locale::En => format!("{} misses {target}.", the(&missile)),
            Locale::Uk => format!("{} не влучає в {target}.", capitalize_first(&missile)),
        }
    }

    /// C `hmon_hitmon_weapon_ranged` (uhitm.c:905): "As you hit the newt,
    /// your boomerang breaks into splinters."
    pub fn boomerang_splinters(
        mon: &str,
        more_than_1: bool,
        o: ObjName<'_>,
        locale: Locale,
    ) -> String {
        let one = if more_than_1 { "one of " } else { "" };
        match locale {
            Locale::En => format!(
                "As you hit {mon}, {one}your {} breaks into splinters.",
                xname(o, locale)
            ),
            Locale::Uk => format!(
                "Коли ви влучаєте в {mon}, {} розлітається на скалки.",
                xname(o, locale)
            ),
        }
    }

    /// C `thitu` (mthrowu.c:117-120): "A boomerang misses you.", "You are
    /// almost hit by a boomerang." (`close`).
    pub fn thitu_miss(onm: &str, close: bool, locale: Locale) -> String {
        match (locale, close) {
            (Locale::En, false) => format!("{} {} you.", capitalize_first(onm), otense(1, "miss")),
            (Locale::En, true) => format!("You are almost hit by {onm}."),
            (Locale::Uk, false) => format!("{} пролітає повз вас.", capitalize_first(onm)),
            (Locale::Uk, true) => format!("{} ледь не влучає у вас.", capitalize_first(onm)),
        }
    }

    /// C `thitu` (mthrowu.c:124): "You are hit by a boomerang!"
    pub fn thitu_hit(onm: &str, dam: i32, locale: Locale) -> String {
        let force = if dam < 0 {
            "?"
        } else if dam <= 4 {
            "."
        } else {
            "!"
        };
        match locale {
            Locale::En => format!("You are hit by {onm}{force}"),
            Locale::Uk => format!("У вас влучає {onm}{force}"),
        }
    }

    /// C `boomhit` (zap.c:4213, 4222).
    pub fn boomerang_line(caught: bool, locale: Locale) -> &'static str {
        match (locale, caught) {
            (Locale::En, true) => "You skillfully catch the boomerang.",
            (Locale::En, false) => "Klonk!",
            (Locale::Uk, true) => "Ви вправно ловите бумеранг.",
            (Locale::Uk, false) => "Клонк!",
        }
    }

    /// C `hitfloor` (dothrow.c:639): "A dagger hits the floor."
    pub fn hits_surface(o: ObjName<'_>, verb: &str, surface: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} {} the {surface}.",
                doname2(o, locale),
                otense(o.quan, verb)
            ),
            Locale::Uk => format!("{} падає на підлогу.", doname2(o, locale)),
        }
    }

    /// C `toss_up` (dothrow.c:1284): "A dagger hits the ceiling, then falls
    /// back on top of your head."; `hits` false: "almost hits".
    pub fn toss_up_falls(o: ObjName<'_>, hits: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let action = if hits { "hits" } else { "almost hits" };
                format!(
                    "{} {action} the ceiling, then falls back on top of your head.",
                    doname2(o, locale)
                )
            }
            Locale::Uk => format!(
                "{} б'ється об стелю й падає вам на голову.",
                doname2(o, locale)
            ),
        }
    }

    /// C `toss_up` (dothrow.c:1269): "A potion of water hits the ceiling."
    pub fn toss_up_breaks(o: ObjName<'_>, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} hits the ceiling.", doname2(o, locale)),
            Locale::Uk => format!("{} б'ється об стелю.", doname2(o, locale)),
        }
    }

    /// C `toss_up` (dothrow.c:1312): "Your helm fails to protect you."
    pub fn helm_fails(helm: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your {helm} fails to protect you."),
            Locale::Uk => "Шолом вас не рятує.".into(),
        }
    }

    /// C `toss_up` (dothrow.c:1408).
    pub fn toss_up_stoned(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You turn to stone.",
            Locale::Uk => "Ви перетворюєтесь на камінь.",
        }
    }

    /// C `toss_up` (dothrow.c:1338, 1387, 1396, 1416).
    pub fn toss_up_head(line: TossUpHead<'_>, locale: Locale) -> String {
        match (locale, line) {
            (Locale::En, TossUpHead::DoesntHurt) => "It doesn't hurt.".into(),
            (Locale::En, TossUpHead::HardHelmet) => {
                "Fortunately, you are wearing a hard helmet.".into()
            }
            (Locale::En, TossUpHead::NoProtect(helm)) => {
                format!("Your {helm} does not protect you.")
            }
            (Locale::En, TossUpHead::SilverSears) => "The silver sears you!".into(),
            (Locale::Uk, TossUpHead::DoesntHurt) => "Не боляче.".into(),
            (Locale::Uk, TossUpHead::HardHelmet) => "На щастя, на вас твердий шолом.".into(),
            (Locale::Uk, TossUpHead::NoProtect(helm)) => format!("{helm} вас не захищає."),
            (Locale::Uk, TossUpHead::SilverSears) => "Срібло обпікає вас!".into(),
        }
    }

    /// C `breakmsg` (dothrow.c:2635-2650).
    pub fn breakmsg(line: BreakLine<'_>, locale: Locale) -> String {
        match (locale, line) {
            (Locale::En, BreakLine::Shatter(o, pieces)) => {
                let s = if o.quan == 1 { "s" } else { "" };
                let pieces = if pieces {
                    " into a thousand pieces"
                } else {
                    ""
                };
                format!("{} shatter{s}{pieces}!", doname2(o, locale))
            }
            (Locale::En, BreakLine::HearShatter) => "You hear something shatter!".into(),
            (Locale::En, BreakLine::Splat) => "Splat!".into(),
            (Locale::En, BreakLine::Mess) => "What a mess!".into(),
            (Locale::En, BreakLine::Splash) => "Splash!".into(),
            (Locale::Uk, BreakLine::Shatter(o, _)) => {
                format!("{} розбивається!", doname2(o, locale))
            }
            (Locale::Uk, BreakLine::HearShatter) => "Ви чуєте, як щось розбилося!".into(),
            (Locale::Uk, BreakLine::Splat) => "Шльоп!".into(),
            (Locale::Uk, BreakLine::Mess) => "Ну й безлад!".into(),
            (Locale::Uk, BreakLine::Splash) => "Бризь!".into(),
        }
    }

    /// C `breakobj` (dothrow.c:2508).
    pub fn peculiar_odor(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You smell a peculiar odor...",
            Locale::Uk => "Ви відчуваєте дивний запах...",
        }
    }
}

/// A line of `toss_up` about the hero's head.
#[derive(Debug, Clone, Copy)]
pub enum TossUpHead<'a> {
    DoesntHurt,
    HardHelmet,
    NoProtect(&'a str),
    SilverSears,
}

/// A line of `breakmsg`.
#[derive(Debug, Clone, Copy)]
pub enum BreakLine<'a> {
    /// "%s shatter%s%s!": the object, and " into a thousand pieces".
    Shatter(ObjName<'a>, bool),
    HearShatter,
    Splat,
    Mess,
    Splash,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinals_as_c() {
        let got: Vec<_> = [1, 2, 3, 4, 11, 12, 13, 21, 22, 101].map(ordin).into();
        let want = ["st", "nd", "rd", "th", "th", "th", "th", "st", "nd", "st"];
        assert_eq!(got, want);
    }

    #[test]
    fn missile_lines_read_as_c() {
        let o = ObjName {
            name: "arrow",
            quan: 1,
            spe: Some(2),
        };
        let golem = mon_nam("straw golem", true, Locale::En);
        let hit = Messages::missile_hits(o, Some(1), &golem, "!", Locale::En);
        assert_eq!(hit, "The 1st arrow hits the straw golem!");
        let miss = Messages::missile_misses(o, None, &golem, Locale::En);
        assert_eq!(miss, "The arrow misses the straw golem.");
        let shoot = Messages::you_volley(true, 2, o, Locale::En);
        assert_eq!(shoot, "You shoot 2 arrows.");
    }
}
