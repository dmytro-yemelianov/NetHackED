//! Riding (C steed.c): the saddle, mounting, the kicked steed and the ways
//! off it; and what happens to a rider elsewhere.

use crate::monnam::{monverbself, Sex};
use crate::{capitalize_first, Locale, Messages};

/// `use_saddle`, `maybewakesteed` and `loot_mon`; `mon_nam`, or `Monnam`
/// where the name opens the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaddleLine<'a> {
    Yourself,
    NeedsNoOther(&'a str),
    Touch(&'a str),
    Shame,
    WouldMind(&'a str),
    NoSuchCreature,
    PutOn(&'a str),
    /// `leash`: it loses its leash as well.
    Resists {
        who: &'a str,
        leash: bool,
    },
    WakesUp(&'a str),
    /// `x_monnam` without the saddle.
    AskRemove(&'a str),
    NoLimbs,
    StuckTo(&'a str),
    /// `thesimpleoname` of the saddle.
    TakenOff(&'a str, &'a str),
}

/// `mount_steed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MountLine<'a> {
    Already(&'a str),
    DesignatedDriver,
    WontFit,
    Burdened,
    /// `a_monnam` of the long worm.
    LetAloneTail(&'a str),
    /// The name of her leg.
    CannotSwing(&'a str),
    StuckHere,
    NotSaddled(&'a str),
    /// `mon_nam`, `mhe` and `an(trapname)`.
    Trapped(&'a str, &'a str, &'a str),
    UnderWater,
    NoSuchCreature,
    CannotReach(&'a str),
    StiffArmor {
        rusty: bool,
        who: &'a str,
    },
    SlipsAway(&'a str),
    Slip(&'a str),
    FloatsUp(&'a str),
    Mounted(&'a str),
    TakeFlight(&'a str),
    NotStealthy,
}

/// `kick_steed`; the first two take `mhe`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KickSteed<'a> {
    Stirs(&'a str),
    NoResponse(&'a str),
    Rouses(&'a str, Sex),
    Kicked(&'a str),
    Gallops(&'a str),
}

/// `dismount_steed` and `poly_steed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DismountLine<'a> {
    Thrown(&'a str),
    /// `u_locomotion("fall")` and `mon_nam`.
    OffOf(&'a str, &'a str),
    NoLongerRide(&'a str),
    /// The curse of the saddle was known.
    Cursed {
        known: bool,
    },
    NowhereToStand,
    /// `pmname`.
    NoName(&'a str),
    OutOfRain,
    Dismounted(&'a str),
    LessNoisy,
    /// `surface()`.
    FallsInto(&'a str, &'a str),
    PulledIntoLava(&'a str),
    /// `x_monnam`; whether its shape is another now.
    Adjust {
        who: &'a str,
        new: bool,
    },
}

impl Messages {
    // C: steed.c use_saddle, mount_steed, maybewakesteed; pickup.c loot_mon
    pub fn saddle_line(line: SaddleLine, locale: Locale) -> String {
        use SaddleLine::*;
        match (locale, line) {
            (Locale::En, Yourself) => "Saddle yourself?  Very funny...".into(),
            (Locale::En, NeedsNoOther(who)) => format!("{who} doesn't need another one."),
            (Locale::En, Touch(who)) => format!("You touch {who}."),
            (Locale::En, Shame) => "Shame on you!".into(),
            (Locale::En, WouldMind(who)) => format!("I think {who} would mind."),
            (Locale::En, NoSuchCreature) => "You can't saddle such a creature.".into(),
            (Locale::En, PutOn(who)) => format!("You put the saddle on {who}."),
            (Locale::En, Resists { who, leash: false }) => format!("{who} resists!"),
            (Locale::En, Resists { who, leash: true }) => {
                format!("{who} resists and its leash comes off!")
            }
            (Locale::En, WakesUp(who)) => format!("{who} wakes up."),
            (Locale::En, AskRemove(who)) => {
                format!("Do you want to remove the saddle from {who}?")
            }
            (Locale::En, NoLimbs) => "You can't do that without limbs.".into(),
            (Locale::En, StuckTo(who)) => {
                format!("You can't.  The saddle seems to be stuck to {who}.")
            }
            (Locale::En, TakenOff(saddle, who)) => format!("You take {saddle} off of {who}."),
            (Locale::Uk, Yourself) => "Осідлати себе?  Дуже смішно...".into(),
            (Locale::Uk, NeedsNoOther(who)) => format!("{who} вже має сідло."),
            (Locale::Uk, Touch(who)) => format!("Ви торкаєтеся: {who}."),
            (Locale::Uk, Shame) => "Як вам не соромно!".into(),
            (Locale::Uk, WouldMind(who)) => format!("Гадаю, {who} буде проти."),
            (Locale::Uk, NoSuchCreature) => "Таку істоту не осідлати.".into(),
            (Locale::Uk, PutOn(who)) => format!("Ви кладете сідло на спину: {who}."),
            (Locale::Uk, Resists { who, leash: false }) => format!("{who} опирається!"),
            (Locale::Uk, Resists { who, leash: true }) => {
                format!("{who} опирається, і повідець спадає!")
            }
            (Locale::Uk, WakesUp(who)) => format!("{who} прокидається."),
            (Locale::Uk, AskRemove(who)) => format!("Зняти сідло? Його носить {who}."),
            (Locale::Uk, NoLimbs) => "Без кінцівок цього не зробити.".into(),
            (Locale::Uk, StuckTo(who)) => {
                format!("Не виходить.  Сідло наче прилипло; його носить {who}.")
            }
            (Locale::Uk, TakenOff(saddle, who)) => {
                format!("Ви знімаєте {saddle}; його носив скакун: {who}.")
            }
        }
    }

    // C: steed.c mount_steed
    pub fn mount_line(line: MountLine, locale: Locale) -> String {
        match locale {
            Locale::En => mount_en(line),
            Locale::Uk => mount_uk(line),
        }
    }

    /// "Kick your steed?"
    // C: dokick.c dokick
    pub fn kick_your_steed(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Kick your steed?",
            Locale::Uk => "Копнути свого скакуна?",
        }
    }

    // C: steed.c kick_steed; dokick.c dokick
    pub fn kick_steed_line(line: KickSteed, locale: Locale) -> String {
        use KickSteed::*;
        match (locale, line) {
            (Locale::En, Stirs(he)) => format!("{} stirs.", capitalize_first(he)),
            (Locale::En, NoResponse(he)) => {
                format!("{} does not respond.", capitalize_first(he))
            }
            (Locale::En, Rouses(he, sex)) => {
                format!(
                    "{}!",
                    monverbself(&capitalize_first(he), "rouse", None, sex)
                )
            }
            (Locale::En, Kicked(who)) => format!("You kick {who}."),
            (Locale::En, Gallops(who)) => format!("{who} gallops!"),
            (Locale::Uk, Stirs(he)) => format!("{} ворушиться.", capitalize_first(he)),
            (Locale::Uk, NoResponse(he)) => format!("{} не реагує.", capitalize_first(he)),
            (Locale::Uk, Rouses(he, _)) => format!("{} прокидається!", capitalize_first(he)),
            (Locale::Uk, Kicked(who)) => format!("Ви копаєте: {who}."),
            (Locale::Uk, Gallops(who)) => format!("{who} переходить у галоп!"),
        }
    }

    // C: steed.c dismount_steed, poly_steed
    pub fn dismount_line(line: DismountLine, locale: Locale) -> String {
        match locale {
            Locale::En => dismount_en(line),
            Locale::Uk => dismount_uk(line),
        }
    }
}

// C: steed.c mount_steed
fn mount_en(line: MountLine) -> String {
    use MountLine::*;
    match line {
        Already(who) => format!("You are already riding {who}."),
        DesignatedDriver => "Maybe you should find a designated driver.".into(),
        WontFit => "You won't fit on a saddle.".into(),
        Burdened => "You can't do that while carrying so much stuff.".into(),
        LetAloneTail(who) => format!("You couldn't ride {who}, let alone its tail."),
        CannotSwing(leg) => format!("You are unable to swing your {leg} over."),
        StuckHere => "You are stuck here for now.".into(),
        NotSaddled(who) => format!("{who} is not saddled."),
        Trapped(who, he, trap) => {
            format!("You can't mount {who} while {he}'s trapped in {trap}.")
        }
        // not modelled: hliquid, a hallucinating hero's liquid (M7)
        UnderWater => "You can't ride that creature while under water.".into(),
        NoSuchCreature => "You can't ride such a creature.".into(),
        CannotReach(who) => format!("You cannot reach {who}."),
        StiffArmor { rusty, who } => {
            let how = if rusty { "rusty" } else { "corroded" };
            format!("Your {how} armor is too stiff to be able to mount {who}.")
        }
        SlipsAway(who) => format!("{who} slips away from you."),
        Slip(who) => format!("You slip while trying to get on {who}."),
        FloatsUp(who) => format!("{who} magically floats up!"),
        Mounted(who) => format!("You mount {who}."),
        TakeFlight(who) => format!("You and {who} take flight together."),
        NotStealthy => "You aren't stealthy anymore.".into(),
    }
}

fn mount_uk(line: MountLine) -> String {
    use MountLine::*;
    match line {
        Already(who) => format!("Ви вже верхи; ваш скакун: {who}."),
        DesignatedDriver => "Може, вам краще знайти тверезого водія.".into(),
        WontFit => "Ви не вміститеся в сідлі.".into(),
        Burdened => "З такою ношею цього не зробити.".into(),
        LetAloneTail(who) => format!("На цьому не поїздиш, а на хвості й поготів: {who}."),
        CannotSwing(_) => "Вам не вдається перекинути ногу.".into(),
        StuckHere => "Поки що ви тут застрягли.".into(),
        NotSaddled(who) => format!("{who} без сідла."),
        Trapped(who, _, trap) => format!("Не сісти верхи: {who} у пастці ({trap})."),
        UnderWater => "Під водою на такій істоті не поїдеш.".into(),
        NoSuchCreature => "На такій істоті не поїдеш.".into(),
        CannotReach(who) => format!("Вам не дотягтися: {who}."),
        StiffArmor { rusty, .. } => {
            let how = if rusty {
                "іржавий"
            } else {
                "роз'їдений"
            };
            format!("Ваш {how} обладунок не гнеться, верхи не сісти.")
        }
        SlipsAway(who) => format!("{who} вислизає від вас."),
        Slip(who) => format!("Ви зісковзуєте, намагаючись сісти верхи: {who}."),
        FloatsUp(who) => format!("{who} чарівним чином здіймається вгору!"),
        Mounted(who) => format!("Ви сідаєте верхи: {who}."),
        TakeFlight(who) => format!("Ви та {who} разом злітаєте."),
        NotStealthy => "Ви вже не рухаєтеся нечутно.".into(),
    }
}

// C: steed.c dismount_steed, poly_steed
fn dismount_en(line: DismountLine) -> String {
    use DismountLine::*;
    match line {
        Thrown(who) => format!("You are thrown off of {who}!"),
        OffOf(verb, who) => format!("You {verb} off of {who}!"),
        NoLongerRide(who) => format!("You can no longer ride {who}."),
        Cursed { known } => {
            let is = if known { "is" } else { "seems to be" };
            format!("You can't.  The saddle {is} cursed.")
        }
        NowhereToStand => "You can't.  There isn't anywhere for you to stand.".into(),
        NoName(what) => {
            let what = crate::an(what);
            format!("You've been through the dungeon on {what} with no name.")
        }
        OutOfRain => "It felt good to get out of the rain.".into(),
        Dismounted(who) => format!("You dismount {who}."),
        LessNoisy => "You seem less noisy now.".into(),
        FallsInto(who, surface) => format!("{who} falls into the {surface}!"),
        // not modelled: hliquid, a hallucinating hero's liquid (M7)
        PulledIntoLava(who) => format!("{who} is pulled into the lava!"),
        Adjust { who, new } => {
            let who = match new {
                true => who.replacen("your ", "your new ", 1),
                false => who.into(),
            };
            format!("You adjust yourself in the saddle on {who}.")
        }
    }
}

fn dismount_uk(line: DismountLine) -> String {
    use DismountLine::*;
    match line {
        Thrown(who) => format!("{who} скидає вас!"),
        OffOf(_, who) => format!("Ви падаєте зі скакуна: {who}!"),
        NoLongerRide(who) => format!("Ви більше не можете їздити верхи: {who}."),
        Cursed { known: true } => "Не виходить.  Сідло прокляте.".into(),
        Cursed { known: false } => "Не виходить.  Сідло, здається, прокляте.".into(),
        NowhereToStand => "Не виходить.  Вам нема де стати.".into(),
        NoName(what) => {
            let what = crate::tn(what, Locale::Uk);
            format!("Ви мандрували підземеллям на безіменному скакуні: {what}.")
        }
        OutOfRain => "Приємно було сховатися від дощу.".into(),
        Dismounted(who) => format!("Ви злазите зі скакуна: {who}."),
        LessNoisy => "Тепер від вас наче менше шуму.".into(),
        FallsInto(who, _) => format!("{who} падає у воду!"),
        PulledIntoLava(who) => format!("{who} тоне в лаві!"),
        Adjust { who, .. } => format!("Ви вмощуєтеся в сідлі: {who}."),
    }
}
