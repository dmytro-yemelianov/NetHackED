//! The lines of hurtling, of knockback and of a stun (card M1): C dothrow.c
//! `hurtle`, `hurtle_step`, `mhurtle_step`, uhitm.c `mhitm_knockback`,
//! potion.c `make_stunned`.

use nethacked_types::Locale;

use super::{him, pick};
use crate::grammar::{an, cap_the, otense, vtense};
use crate::monnam::{monnam_cap, some_mon_nam, some_monnam_cap, MonsterView};
use crate::{capitalize_first, Messages, MonGender};

impl Messages {
    /// C `boomhit` (zap.c:4222): a boomerang falls on a sink.
    pub fn boomerang_klonk(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Klonk!",
            Locale::Uk => "Брязь!",
        }
    }

    /// C `m_throw` (mthrowu.c:806): the flight ends at a sink.
    pub fn missile_onto_sink(missile: &str, many: bool, hallu: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let falls = otense(many, if hallu { "plop" } else { "drop" });
                format!("{} {falls} onto the sink.", cap_the(missile))
            }
            Locale::Uk if hallu => format!("{} плюхається на раковину.", capitalize_first(missile)),
            Locale::Uk => format!("{} падає на раковину.", capitalize_first(missile)),
        }
    }

    /// C `hurtle` (dothrow.c:1116): "You hurtle in the opposite direction."
    pub fn hurtle_away(far: bool, locale: Locale) -> &'static str {
        match (locale, far) {
            (Locale::En, true) => "You hurtle in the opposite direction.",
            (Locale::En, false) => "You float in the opposite direction.",
            (Locale::Uk, true) => "Вас відкидає у протилежному напрямку.",
            (Locale::Uk, false) => "Ви пропливаєте у протилежному напрямку.",
        }
    }

    /// C `hurtle_step` (dothrow.c:785).
    pub fn spirits_hold_back(locale: Locale) -> &'static str {
        pick(
            locale,
            "You feel the spirits holding you back.",
            "Ви відчуваєте, як духи стримують вас.",
        )
    }

    /// C `hurtle_step` (dothrow.c:810).
    pub fn hit_door_frame(locale: Locale) -> &'static str {
        pick(
            locale,
            "You hit the door frame!",
            "Ви вдаряєтеся об одвірок!",
        )
    }

    /// C `hurtle_step` (dothrow.c:811).
    pub fn ouch(locale: Locale) -> &'static str {
        pick(locale, "Ouch!", "Ой!")
    }

    /// C `hurtle_step` (dothrow.c:817): "You bump into a boulder.  Ouch!"
    pub fn bump_into_boulder(boulder: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You bump into a {boulder}.  Ouch!"),
            Locale::Uk => format!("Ви врізаєтеся у {boulder}.  Ой!"),
        }
    }

    /// C `hurtle_step` (dothrow.c:821).
    pub fn smack_into_something(locale: Locale) -> &'static str {
        pick(locale, "You smack into something!", "Ви в щось врізаєтеся!")
    }

    /// C `hurtle_step` (dothrow.c:830).
    pub fn wedged_in_crevice(too_much: bool, locale: Locale) -> &'static str {
        match (locale, too_much) {
            (Locale::En, true) => {
                "You and all your belongings get forcefully wedged into a crevice."
            }
            (Locale::En, false) => "You get forcefully wedged into a crevice.",
            (Locale::Uk, true) => "Вас з усіма речами силоміць заклинює в щілині.",
            (Locale::Uk, false) => "Вас силоміць заклинює в щілині.",
        }
    }

    /// C `hurtle_step` (dothrow.c:863, 865): "You bump into a newt.", or
    /// "You find a newt by bumping into it." `mnam` is `x_monnam`'s; `found`
    /// the gender of `noit_mhim`.
    pub fn bump_into_mon(mnam: &str, found: Option<MonGender>, locale: Locale) -> String {
        match (locale, found) {
            (Locale::En, Some(g)) => {
                let him = him(g, locale);
                format!("You find {mnam} by bumping into {him}.")
            }
            (Locale::En, None) => format!("You bump into {mnam}."),
            (Locale::Uk, Some(_)) => format!("Ви знаходите {mnam}, врізавшись у нього."),
            (Locale::Uk, None) => format!("Ви врізаєтеся у {mnam}."),
        }
    }

    /// C `hurtle_step` (dothrow.c:890).
    pub fn abrupt_halt(locale: Locale) -> &'static str {
        pick(
            locale,
            "You come to an abrupt halt!",
            "Ви різко зупиняєтеся!",
        )
    }

    /// C `hurtle_step` (dothrow.c:951): over the vibrating square.
    pub fn square_vibrates(locale: Locale) -> &'static str {
        pick(
            locale,
            "The ground vibrates as you pass it.",
            "Земля вібрує, коли ви пролітаєте над нею.",
        )
    }

    /// C `hurtle_step` (dothrow.c:964): "You pass right over a `<trap>`."
    /// with `trapname(ttyp, FALSE)`.
    pub fn pass_right_over(trap: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You pass right over {}.", an(trap)),
            Locale::Uk => format!("Ви пролітаєте прямо над пасткою: {trap}."),
        }
    }

    /// C `hurtle_step` (dothrow.c:931, 934): over a moat, a pool or lava.
    pub fn move_over(what: &str, lava: bool, locale: Locale) -> String {
        match (locale, lava) {
            (Locale::En, true) => "You move over some lava.".into(),
            (Locale::En, false) => format!("You move over {}.", an(what)),
            (Locale::Uk, true) => "Ви пролітаєте над лавою.".into(),
            (Locale::Uk, false) => format!("Ви пролітаєте над {what}."),
        }
    }

    /// C `mhurtle` (dothrow.c:1144).
    pub fn mon_wont_budge(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} doesn't budge!"),
            Locale::Uk => format!("{who} не зрушує з місця!"),
        }
    }

    /// C `mhurtle_step` (dothrow.c:1029): "The ogre bumps into a newt."
    pub fn mon_bumps_into(mon: &MonsterView, other: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} bumps into {other}."),
            Locale::Uk => format!("{who} врізається у {other}."),
        }
    }

    /// C `mhurtle_step` (dothrow.c:1045).
    pub fn mon_bumps_into_you(mon: &MonsterView, locale: Locale) -> String {
        let who = some_monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} bumps into you."),
            Locale::Uk => format!("{who} врізається у вас."),
        }
    }

    /// C `mhitm_knockback` (uhitm.c:5348): `steed` is "and `<steed>` ".
    pub fn you_dont_budge(steed: Option<&str>, locale: Locale) -> String {
        let steed = steed.unwrap_or("");
        match locale {
            Locale::En => format!("You {steed}don't budge."),
            Locale::Uk => format!("Ви {steed}не зрушуєте з місця."),
        }
    }

    /// C `mhitm_knockback` (uhitm.c:5350).
    pub fn mon_doesnt_budge(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} doesn't budge."),
            Locale::Uk => format!("{who} не зрушує з місця."),
        }
    }

    /// C `mhitm_knockback` (uhitm.c:5372): "The red dragon knocks you back
    /// with a forceful blow!" `agr` and `def` are the attacker's and the
    /// defender's names, `None` for the hero; `how` is "back", "backward" or "out of your saddle".
    pub fn knocks_back(
        agr: Option<&str>,
        def: Option<&str>,
        how: &str,
        forceful: bool,
        blow: bool,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let agr = agr.unwrap_or("You");
                let def = def.unwrap_or("you");
                let knock = vtense(Some(agr), "knock");
                let force = if forceful { "forceful" } else { "powerful" };
                let blow = if blow { "blow" } else { "strike" };
                format!("{agr} {knock} {def} {how} with a {force} {blow}!")
            }
            Locale::Uk => {
                let def = def.unwrap_or("вас");
                let force = if forceful {
                    "сильним"
                } else {
                    "потужним"
                };
                match agr {
                    Some(agr) => format!("{agr} відкидає {def} {how} {force} ударом!"),
                    None => format!("Ви відкидаєте {def} {how} {force} ударом!"),
                }
            }
        }
    }

    /// C `mhitm_knockback`'s `knockedhow`.
    pub fn knocked_how(dismount: bool, moves: bool, locale: Locale) -> &'static str {
        match (locale, dismount, moves) {
            (Locale::En, true, _) => "out of your saddle",
            (Locale::En, false, true) => "backward",
            (Locale::En, false, false) => "back",
            (Locale::Uk, true, _) => "з сідла",
            (Locale::Uk, false, _) => "назад",
        }
    }

    /// C `mhitm_knockback` (uhitm.c:5377): the hero feels an unseen foe go.
    pub fn feel_knocked(mon: &MonsterView, how: &str, locale: Locale) -> String {
        let who = some_mon_nam(mon, locale);
        match locale {
            Locale::En => format!("You feel {who} be knocked {how}!"),
            Locale::Uk => format!("Ви відчуваєте, як {who} відкидає {how}!"),
        }
    }
}
