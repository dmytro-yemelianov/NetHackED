//! The lines of the findings carried to the attacks' last wave (card Q1): a
//! corpse that revives (C do.c `revive_corpse`, `revive_mon`); the markers
//! card Q2 ported are in `fix/markers.rs`, `fix/thrown.rs`, `fix/killer.rs`
//! and `fix/poison.rs`, its refused search and rest in `fix/safety.rs`, the
//! armor a disintegration breath destroys in `fix/dust.rs`, a zap from
//! inside an engulfer in `fix/engulfed.rs`; card S10's end of a stun in
//! `fix/timeout.rs`.

mod dust;
mod engulfed;
mod killer;
mod markers;
mod poison;
mod safety;
mod thrown;
mod timeout;

pub use dust::ArmorDust;
pub(crate) use killer::named_killer_uk;
pub use markers::Lapidify;
pub use safety::SafeCmd;

use nethacked_types::Locale;

use crate::grammar::{an, cap_the};
use crate::monnam::{adjmonnam_cap, mon_nam, monnam_cap, MonsterView};
use crate::{capitalize_first, Messages};

/// The Rider whose revival has its own sight (C `revive_corpse`, do.c:2165).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiderRise {
    /// No Rider.
    None,
    /// Death: " in a whirl of spectral skulls".
    Death,
    /// Pestilence: " in a churning pillar of flies".
    Pestilence,
    /// Famine: " in a ring of withered crops".
    Famine,
}

impl RiderRise {
    fn effect(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (_, Self::None) => "",
            (Locale::En, Self::Death) => " in a whirl of spectral skulls",
            (Locale::En, Self::Pestilence) => " in a churning pillar of flies",
            (Locale::En, Self::Famine) => " in a ring of withered crops",
            (Locale::Uk, Self::Death) => " у вихорі примарних черепів",
            (Locale::Uk, Self::Pestilence) => " у клубочучому стовпі мух",
            (Locale::Uk, Self::Famine) => " у колі зів'ялих посівів",
        }
    }
}

/// The revived one, "bite-covered" if its corpse was eaten from (C
/// `Adjmonnam(mtmp, "bite-covered")`, else `Monnam`).
fn revived(mon: &MonsterView, chewed: bool, locale: Locale) -> String {
    match chewed {
        false => monnam_cap(mon, locale),
        true => adjmonnam_cap(mon, Messages::bite_covered(locale), locale),
    }
}

/// What the hero sees of the monster a displacer's corpse puts out of its way
/// (C `revive_mon`, do.c:2267).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bumped {
    /// She sees it no more.
    Vanishes,
    /// She did not see it before.
    Appears,
    /// She sees it in another place.
    Teleports,
}

impl Messages {
    /// C `revive_mon` (do.c:2267): "The newt vanishes."
    pub fn bumped_by_corpse(who: &str, how: Bumped, locale: Locale) -> String {
        let does = match (locale, how) {
            (Locale::En, Bumped::Vanishes) => "vanishes",
            (Locale::En, Bumped::Appears) => "appears",
            (Locale::En, Bumped::Teleports) => "teleports",
            (Locale::Uk, Bumped::Vanishes) => "зникає",
            (Locale::Uk, Bumped::Appears) => "з'являється",
            (Locale::Uk, Bumped::Teleports) => "телепортується",
        };
        format!("{who} {does}.")
    }

    /// C `revive_corpse` (do.c:2131, 2173): the adjective of a corpse that
    /// was eaten from.
    pub fn bite_covered(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "bite-covered",
            Locale::Uk => "обкусаний",
        }
    }

    /// C `revive_corpse` (do.c:2156): "The troll corpse writhes out of your
    /// grasp!"; `cname` is `corpse_xname`'s singular.
    pub fn corpse_writhes_from_grasp(cname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The {cname} writhes out of your grasp!"),
            Locale::Uk => format!("{} вислизає з вашої руки!", capitalize_first(cname)),
        }
    }

    /// C `revive_corpse` (do.c:2158): "You feel squirming in your backpack!"
    pub fn squirming_in_backpack(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel squirming in your backpack!",
            Locale::Uk => "Ви відчуваєте, як щось звивається у вашому наплічнику!",
        }
    }

    /// C `revive_corpse` (do.c:2173): "The troll rises from the dead!"
    pub fn rises_from_the_dead(
        mon: &MonsterView,
        chewed: bool,
        rider: RiderRise,
        locale: Locale,
    ) -> String {
        let who = revived(mon, chewed, locale);
        let effect = rider.effect(locale);
        match locale {
            Locale::En => format!("{who} rises from the dead{effect}!"),
            Locale::Uk => format!("{who} повстає з мертвих{effect}!"),
        }
    }

    /// C `revive_corpse` (do.c:2178): "The troll corpse disappears!"
    pub fn corpse_disappears(cname: &str, rider: RiderRise, locale: Locale) -> String {
        let effect = rider.effect(locale);
        match locale {
            Locale::En => format!("{} disappears{effect}!", cap_the(cname)),
            Locale::Uk => format!("{} зникає{effect}!", capitalize_first(cname)),
        }
    }

    /// C `revive_corpse` (do.c:2186): "Startled, the gnome drops a troll
    /// corpse as it revives!"
    pub fn startled_drops(
        carrier: &MonsterView,
        cname: &str,
        revives: bool,
        locale: Locale,
    ) -> String {
        let who = mon_nam(carrier, locale);
        match (locale, revives) {
            (Locale::En, true) => format!("Startled, {who} drops {} as it revives!", an(cname)),
            (Locale::En, false) => format!("Startled, {who} drops {} as it disappears!", an(cname)),
            (Locale::Uk, true) => format!("Наляканий, {who} впускає {cname}, і той оживає!"),
            (Locale::Uk, false) => format!("Наляканий, {who} впускає {cname}, і той зникає!"),
        }
    }

    /// C `revive_corpse` (do.c:2190): "The troll suddenly appears!"
    pub fn revived_appears(mon: &MonsterView, chewed: bool, locale: Locale) -> String {
        let who = revived(mon, chewed, locale);
        match locale {
            Locale::En => format!("{who} suddenly appears!"),
            Locale::Uk => format!("{who} раптом з'являється!"),
        }
    }

    /// C `revive_corpse` (do.c:2205): "A troll writhes out of the gnome's
    /// sack!"; `who` is `Amonnam` or "Something", `sack` its `yname`.
    pub fn writhes_out_of(who: &str, sack: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} writhes out of {sack}!"),
            Locale::Uk => format!("{who} вислизає з {sack}!"),
        }
    }

    /// C `revive_corpse` (do.c:2208): "A troll writhes out of a sack in your
    /// pack!"; `verb` is `locomotion(mtmp->data, "writhes")`.
    pub fn out_of_sack_in_pack(who: &str, verb: &str, sack: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} {verb} out of {} in your pack!", an(sack)),
            Locale::Uk => format!("{who} {verb} з {sack} у вашому наплічнику!"),
        }
    }

    /// C `revive_corpse` (do.c:2208): the default verb that `locomotion`
    /// changes, "writhes".
    pub fn writhes_verb(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "writhes",
            Locale::Uk => "вислизає",
        }
    }

    /// C `revive_corpse` (do.c:2213): "A troll escapes from a sack!"
    pub fn escapes_from(who: &str, sack: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} escapes from {}!", an(sack)),
            Locale::Uk => format!("{who} вибирається з {sack}!"),
        }
    }

    /// C `revive_mon` (do.c:2286): "You feel less hassled.", "much " less for a
    /// Rider.
    pub fn less_hassled(rider: bool, locale: Locale) -> &'static str {
        match (locale, rider) {
            (Locale::En, false) => "You feel less hassled.",
            (Locale::En, true) => "You feel much less hassled.",
            (Locale::Uk, false) => "Ви відчуваєте, що вас менше турбують.",
            (Locale::Uk, true) => "Ви відчуваєте, що вас значно менше турбують.",
        }
    }

    /// "Something" of C `revive_corpse` (do.c:2200), when the revived one is
    /// not seen.
    pub fn something_cap(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Something",
            Locale::Uk => "Щось",
        }
    }

    /// C `do_attack` (uhitm.c:561): the leprechaun dodged.
    pub fn miss_wildly_and_stumble(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You miss wildly and stumble forwards.",
            Locale::Uk => "Ви шалено промахуєтесь і спотикаєтесь уперед.",
        }
    }

    /// C `do_attack` (uhitm.c:531), the hero too loaded to fight.
    pub fn cannot_fight_loaded(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You cannot fight while so heavily loaded.",
            Locale::Uk => "Ви не можете битися з такою важкою ношею.",
        }
    }

    /// C `spelleffects_check` (spell.c:1280), the hero too loaded to cast.
    pub fn concentration_falters(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your concentration falters while carrying so much stuff.",
            Locale::Uk => "Ваша зосередженість слабне під такою ношею.",
        }
    }

    /// C `spoteffects` (hack.c:3421): "A piercer suddenly drops from the
    /// ceiling!"
    pub fn drops_from_ceiling(who: &str, ceiling: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} suddenly drops from the {ceiling}!"),
            Locale::Uk => format!("{who} раптом падає зі стелі ({ceiling})!"),
        }
    }

    /// C `spoteffects` (hack.c:3426): "Its blow glances off your helmet."
    pub fn blow_glances_off(helm: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Its blow glances off your {helm}."),
            Locale::Uk => format!("Його удар ковзає по вашому {helm}."),
        }
    }

    /// The adjective of C `spoteffects`' `x_monnam(.., "falling", ..)`.
    pub fn falling(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "falling",
            Locale::Uk => "падаючий",
        }
    }

    /// C `spoteffects` (hack.c:3429): "You are almost hit by a falling
    /// piercer!"
    pub fn almost_hit_by_falling(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You are almost hit by {what}!"),
            Locale::Uk => format!("Вас ледь не влучає {what}!"),
        }
    }

    /// C `spoteffects` (hack.c:3434): "You are hit by a falling piercer!"
    pub fn hit_by_falling(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You are hit by {what}!"),
            Locale::Uk => format!("Вас влучає {what}!"),
        }
    }

    /// C `spoteffects` (hack.c:3444): "Your lurker above jumps near you from
    /// the ceiling."
    pub fn jumps_near_you(who: &str, ceiling: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} jumps near you from the {ceiling}."),
            Locale::Uk => format!("{who} зістрибує біля вас зі стелі ({ceiling})."),
        }
    }

    /// C `spoteffects` (hack.c:3447): "You surprise a trapper!"
    pub fn you_surprise(whom: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You surprise {whom}!"),
            Locale::Uk => format!("Ви заскочуєте {whom}!"),
        }
    }

    /// "something" of C `spoteffects` (hack.c:3448), the blind hero's.
    pub fn something(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "something",
            Locale::Uk => "щось",
        }
    }

    /// C `spoteffects` (hack.c:3451): "A lurker above attacks you by
    /// surprise!"
    pub fn attacks_by_surprise(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} attacks you by surprise!"),
            Locale::Uk => format!("{who} нападає на вас зненацька!"),
        }
    }

    /// C `hmon_hitmon_splitmon` (uhitm.c:1629): the hero's iron blow divides
    /// a pudding; `with` is C's `yname(obj)` when she fights with two weapons.
    pub fn divides_as_you_hit(mon: &MonsterView, with: Option<&str>, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, with) {
            (Locale::En, None) => format!("{who} divides as you hit it!"),
            (Locale::En, Some(obj)) => format!("{who} divides as you hit it with {obj}!"),
            (Locale::Uk, None) => format!("{who} розділяється від вашого удару!"),
            (Locale::Uk, Some(obj)) => format!("{who} розділяється від вашого удару: {obj}!"),
        }
    }
}
