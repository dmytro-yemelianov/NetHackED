//! What happens to a rider and her steed outside steed.c: floating, falling,
//! slipping, the engulfer that plucks her off, the glow of the saddle.

use super::zap::pick;
use crate::{capitalize_first, Locale, Messages, WaterPlace};

/// How the names stand: `mon_nam` or `y_monnam`, `Monnam` where the name
/// opens the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiderLine<'a> {
    /// `float_up`.
    CannotStayOn(&'a str),
    /// `float_down`.
    SettlesInSaddle,
    /// `slip_or_trip`: the steed slips, or slides, on the ice, or off it.
    IceSlip {
        who: &'a str,
        slip: bool,
        on: bool,
    },
    LosesBalance,
    /// `slip_or_trip`, by its `rn2(4)`; the plural of her foot.
    Fumbles(u32, &'a str),
    /// `make_stunned`.
    Wobbles,
    /// `rehumanize`; `surface()`.
    ReturnGently(&'a str, &'a str),
    /// `test_move`.
    CannotLead(&'a str),
    /// `toggle_stealth`.
    Noisy(&'a str),
    /// `mhitm_knockback`: the steadfast rider and her steed.
    DontBudge(&'a str),
    /// `polymon`.
    NoLongerResistant(&'a str),
}

/// What takes a rider off her steed's back (C `gulpmu`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plucks {
    Lunges,
    Whirls,
    Flows,
    Oozes,
    Surges,
}

/// How a saddle glows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaddleGlow {
    Black,
    Brown,
    Amber,
}

impl Messages {
    // C: trap.c float_up, float_down; timeout.c slip_or_trip
    pub fn rider_line(line: RiderLine, locale: Locale) -> String {
        match locale {
            Locale::En => rider_en(line),
            Locale::Uk => rider_uk(line),
        }
    }

    /// "you and Trigger", of a rider knocked back or teleported.
    // C: uhitm.c mhitm_knockback; teleport.c scrolltele
    pub fn you_and_steed(steed: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("you and {steed}"),
            Locale::Uk => format!("вас і вашого скакуна ({steed})"),
        }
    }

    /// `Some_Monnam` of the engulfer, `mon_nam` of the steed.
    // C: mhitu.c gulpmu
    pub fn plucks_you_off(who: &str, how: Plucks, steed: &str, locale: Locale) -> String {
        let verb = match how {
            Plucks::Lunges => "lunges",
            Plucks::Whirls => "whirls",
            Plucks::Flows => "flows",
            Plucks::Oozes => "oozes",
            Plucks::Surges => "surges",
        };
        match locale {
            Locale::En => format!("{who} {verb} forward and plucks you off {steed}!"),
            Locale::Uk => format!("{who} кидається вперед і зриває вас зі скакуна: {steed}!"),
        }
    }

    /// `glows` is `Yobjnam2(otmp, "glow")`.
    // C: sit.c rndcurse; read.c seffect_remove_curse
    pub fn saddle_glows_color(glows: &str, color: SaddleGlow, locale: Locale) -> String {
        let color = match color {
            SaddleGlow::Black => pick(locale, "black", "чорним"),
            SaddleGlow::Brown => pick(locale, "brown", "коричневим"),
            SaddleGlow::Amber => pick(locale, "amber", "бурштиновим"),
        };
        format!("{glows} {color}.")
    }

    /// `y_monnam` of the steed that pushes the boulder.
    // C: do.c boulder_hits_pool
    pub fn steed_pushes_into(
        steed: &str,
        boulder: &str,
        what: WaterPlace,
        locale: Locale,
    ) -> String {
        let steed = capitalize_first(steed);
        match locale {
            Locale::En => format!("{steed} pushes {boulder} into the {}.", what.en()),
            Locale::Uk => format!("{steed} зіштовхує {boulder} у {}.", what.acc()),
        }
    }

    /// `between` or `beneath` the steed's feet; `whose` is `y_monnam`.
    // C: steal.c stealgold
    pub fn snatches_gold_from_steed(
        thief: &str,
        beneath: bool,
        (whose, what): (&str, &str),
        locale: Locale,
    ) -> String {
        let whose = crate::grammar::s_suffix(whose);
        match locale {
            Locale::En => {
                let place = if beneath { "beneath" } else { "between" };
                format!("{thief} quickly snatches some gold from {place} {whose} {what}!")
            }
            Locale::Uk => format!("{thief} спритно вихоплює трохи золота з-під вашого скакуна!"),
        }
    }
}

fn rider_en(line: RiderLine) -> String {
    use RiderLine::*;
    match line {
        CannotStayOn(who) => format!("You cannot stay on {who}."),
        SettlesInSaddle => "You settle more firmly in the saddle.".into(),
        IceSlip { who, slip, on } => {
            let verb = if slip { "slips" } else { "slides" };
            format!("{who} {verb} {} the ice.", if on { "on" } else { "off" })
        }
        LosesBalance => "You lose your balance.".into(),
        Fumbles(1, feet) => format!("Your {feet} slip out of the stirrups."),
        Fumbles(2, _) => "You let go of the reins.".into(),
        Fumbles(3, _) => "You bang into the saddle-horn.".into(),
        Fumbles(..) => "You slide to one side of the saddle.".into(),
        Wobbles => "You wobble in the saddle.".into(),
        ReturnGently(who, surface) => {
            format!("You and {who} return gently to the {surface}.")
        }
        CannotLead(who) => format!("You can't lead {who} through that closed door."),
        Noisy(who) => format!("You and {who} are noisy."),
        DontBudge(who) => format!("You and {who} don't budge."),
        NoLongerResistant(who) => format!("No longer petrify-resistant, you touch {who}."),
    }
}

fn rider_uk(line: RiderLine) -> String {
    use RiderLine::*;
    match line {
        CannotStayOn(who) => format!("Вам не втриматися верхи: {who}."),
        SettlesInSaddle => "Ви міцніше вмощуєтеся в сідлі.".into(),
        IceSlip { who, on: true, .. } => format!("{who} ковзає на льоду."),
        IceSlip { who, on: false, .. } => format!("{who} зісковзує з льоду."),
        LosesBalance => "Ви втрачаєте рівновагу.".into(),
        Fumbles(1, _) => "Ваші ноги вислизають зі стремен.".into(),
        Fumbles(2, _) => "Ви випускаєте повід.".into(),
        Fumbles(3, _) => "Ви вдаряєтеся об луку сідла.".into(),
        Fumbles(..) => "Ви з'їжджаєте на один бік сідла.".into(),
        Wobbles => "Ви хитаєтеся в сідлі.".into(),
        ReturnGently(who, _) => format!("Ви та {who} плавно опускаєтеся вниз."),
        CannotLead(who) => format!("Крізь зачинені двері не проїхати: {who}."),
        Noisy(who) => format!("Ви та {who} галасуєте."),
        DontBudge(who) => format!("Ви та {who} не зрушуєте з місця."),
        NoLongerResistant(who) => format!("Без захисту від скам'яніння ви торкаєтеся: {who}."),
    }
}

/// A death by a steed: in the saddle, on the way up or on the way down.
// C: steed.c mount_steed, worn.c mon_break_armor, polyself.c polymon
pub(crate) fn riding_killer_uk(name: &str) -> Option<String> {
    let ways = [
        ("slipped while mounting ", "невдала спроба сісти верхи"),
        ("falling off ", "падіння зі скакуна"),
        ("riding ", "їзда верхи"),
    ];
    let (steed, uk) = ways
        .into_iter()
        .find_map(|(en, uk)| Some((name.strip_prefix(en)?, uk)))?;
    let (_, steed) = steed.split_once(' ')?; // its article
    let steed = steed.strip_prefix("saddled ").unwrap_or(steed);
    Some(format!(
        "{uk}: {}",
        Messages::killer_name(steed, Locale::Uk)
    ))
}
