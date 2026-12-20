//! The lines of a monster's spells (card C1): C mcastu.c `cursetxt`,
//! `castmu`, the `mcast_*` spells and `buzzmu`; sit.c `rndcurse`; potion.c
//! `make_confused` and `make_blinded`.

use nethacked_types::Locale;

use crate::{capitalize_first, Messages};

/// Where a caster takes the hero to be (mcastu.c:71-78, :219-228,
/// :437-445, :714-720): the ending of its line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpellAim {
    /// An undirected spell.
    Undirected,
    /// `Invis && !perceives` and she is not where it thinks.
    NearYou,
    /// `Displaced` and she is not where it thinks.
    Displaced,
    /// At her.
    AtYou,
}

/// A line of the spells with no argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastLine {
    MumbledCurse,
    Flames,
    Frost,
    Resist,
    Missiles,
    NoDeader,
    OutOfBody,
    Lucky,
    DoubleTrouble,
    FieldOfForce,
    SkinItches,
    MomentarilyWeakened,
    SuddenlyWeaker,
    MomentarilyDisoriented,
    StruggleBalance,
    Reel,
    Geyser,
    FirePillar,
    Lightning,
    StiffenBriefly,
    FrozenInPlace,
    MomentarilyDizzy,
    MonstersAware,
    NeedHelp,
    EyesTwitch,
}

/// What a caster of insects is seen to do (mcastu.c:705-720).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsectsSeen {
    Nothing,
    Sticks,
    Summons(SpellAim),
}

fn insects_words(snakes: bool, locale: Locale) -> (&'static str, &'static str) {
    match (locale, snakes) {
        (Locale::En, true) => ("snakes", "a snake"),
        (Locale::En, false) => ("insects", "an insect"),
        (Locale::Uk, true) => ("змій", "змія"),
        (Locale::Uk, false) => ("комах", "комаха"),
    }
}

fn someone(who: Option<&str>, locale: Locale) -> String {
    match (who, locale) {
        (Some(who), _) => who.to_string(),
        (None, Locale::En) => "Something".to_string(),
        (None, Locale::Uk) => "Щось".to_string(),
    }
}

fn sub(fmt: &str, args: &[&str]) -> String {
    args.iter()
        .fold(fmt.to_string(), |s, a| s.replacen("%s", a, 1))
}

impl Messages {
    /// A line of the spells with no argument (mcastu.c, potion.c:316).
    pub fn cast_line(line: CastLine, locale: Locale) -> &'static str {
        let (en, uk) = cast_pair(line);
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }
    /// C `cursetxt` (mcastu.c:80): "%s points %s."
    pub fn caster_points(who: &str, aim: SpellAim, locale: Locale) -> String {
        let (en, uk) = match aim {
            SpellAim::Undirected => ("all around, then curses", "навколо й проклинає"),
            SpellAim::NearYou => (
                "and curses in your general direction",
                "і проклинає кудись у ваш бік",
            ),
            SpellAim::Displaced => (
                "and curses at your displaced image",
                "і проклинає ваш зміщений образ",
            ),
            SpellAim::AtYou => ("at you, then curses", "на вас і проклинає"),
        };
        match locale {
            Locale::En => format!("{who} points {en}."),
            Locale::Uk => format!("{} показує {uk}.", capitalize_first(who)),
        }
    }

    /// C `castmu` (mcastu.c:200): "%s casts a spell at %s!" with "empty
    /// water" or "thin air"; `who` is `None` when it is not seen ("Something").
    pub fn casts_at_nothing(who: Option<&str>, water: bool, locale: Locale) -> String {
        let who = someone(who, locale);
        match (locale, water) {
            (Locale::En, true) => format!("{who} casts a spell at empty water!"),
            (Locale::En, false) => format!("{who} casts a spell at thin air!"),
            (Locale::Uk, true) => format!("{} чаклує в порожню воду!", capitalize_first(&who)),
            (Locale::Uk, false) => format!("{} чаклує в порожнечу!", capitalize_first(&who)),
        }
    }

    /// C `castmu` (mcastu.c:212): "The air crackles around %s."
    pub fn air_crackles(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The air crackles around {who}."),
            Locale::Uk => format!("Повітря тріщить навколо: {who}."),
        }
    }

    /// C `castmu` (mcastu.c:217): "%s casts a spell%s!"; `who` is `None`
    /// when it is not spotted ("Something").
    pub fn casts_a_spell(who: Option<&str>, aim: SpellAim, locale: Locale) -> String {
        let who = someone(who, locale);
        let (en, uk) = match aim {
            SpellAim::Undirected => ("", ""),
            SpellAim::NearYou => (" at a spot near you", " у місце поруч із вами"),
            SpellAim::Displaced => (" at your displaced image", " у ваш зміщений образ"),
            SpellAim::AtYou => (" at you", " у вас"),
        };
        match locale {
            Locale::En => format!("{who} casts a spell{en}!"),
            Locale::Uk => format!("{} чаклує{uk}!", capitalize_first(&who)),
        }
    }

    /// C `m_cure_self` (mcastu.c:312): "%s looks better."
    pub fn looks_better(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} looks better."),
            Locale::Uk => format!("{} виглядає краще.", capitalize_first(who)),
        }
    }

    /// C `mcast_death_touch` (mcastu.c:391), `he` is `mhe(mtmp)`.
    pub fn touch_of_death_used(he: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Oh no, {he}'s using the touch of death!"),
            Locale::Uk => format!("О ні, {he} застосовує дотик смерті!"),
        }
    }

    /// C `mcast_summon_mons` (mcastu.c:429), with `verbalize`'s quotes.
    pub fn destroy_the_thief(plural: bool, locale: Locale) -> &'static str {
        match (locale, plural) {
            (Locale::En, false) => "\"Destroy the thief, my pet!\"",
            (Locale::En, true) => "\"Destroy the thief, my pets!\"",
            (Locale::Uk, false) => "\"Знищ злодія, мій улюбленцю!\"",
            (Locale::Uk, true) => "\"Знищіть злодія, мої улюбленці!\"",
        }
    }

    /// C `mcast_summon_mons` (mcastu.c:437-445): "A monster appears" or
    /// "Monsters appear", and where.
    pub fn monsters_appear(one: bool, aim: SpellAim, locale: Locale) -> String {
        let en = if one {
            "A monster appears"
        } else {
            "Monsters appear"
        };
        let uk = if one {
            "З'являється чудовисько"
        } else {
            "З'являються чудовиська"
        };
        match (locale, aim) {
            (Locale::En, SpellAim::NearYou) => {
                format!(
                    "{en} {} a spot near you!",
                    if one { "at" } else { "around" }
                )
            }
            (Locale::En, SpellAim::Displaced) => {
                format!(
                    "{en} {} your displaced image!",
                    if one { "by" } else { "around" }
                )
            }
            (Locale::En, _) => format!("{en} from nowhere!"),
            (Locale::Uk, SpellAim::NearYou) => format!("{uk} біля місця поруч із вами!"),
            (Locale::Uk, SpellAim::Displaced) => format!("{uk} біля вашого зміщеного образу!"),
            (Locale::Uk, _) => format!("{uk} нізвідки!"),
        }
    }

    /// C `mcast_disappear` (mcastu.c:494): "%s suddenly %s!"
    pub fn caster_disappears(who: &str, transparent: bool, locale: Locale) -> String {
        match (locale, transparent) {
            (Locale::En, false) => format!("{who} suddenly disappears!"),
            (Locale::En, true) => format!("{who} suddenly becomes transparent!"),
            (Locale::Uk, false) => format!("{} раптом зникає!", capitalize_first(who)),
            (Locale::Uk, true) => format!("{} раптом стає прозорим!", capitalize_first(who)),
        }
    }

    /// C `mcast_psi_bolt` (mcastu.c:612-620), by the damage; `head` is
    /// `body_part(HEAD)`.
    pub fn psi_bolt(dmg: i32, head: &str, locale: Locale) -> String {
        let i = usize::from(dmg > 5) + usize::from(dmg > 10) + usize::from(dmg > 20);
        let en = [
            "You get a slight %sache.",
            "Your brain is on fire!",
            "Your %s suddenly aches painfully!",
            "Your %s suddenly aches very painfully!",
        ];
        let uk = [
            "У вас легкий біль: %s.",
            "Ваш мозок палає!",
            "Вам раптом болісно болить %s!",
            "Вам раптом дуже болісно болить %s!",
        ];
        match locale {
            Locale::En => sub(en[i], &[head]),
            Locale::Uk => sub(uk[i], &[head]),
        }
    }

    /// C `mcast_open_wounds` (mcastu.c:633-641), by the damage.
    pub fn open_wounds(dmg: i32, locale: Locale) -> &'static str {
        let i = usize::from(dmg > 5) + usize::from(dmg > 10) + usize::from(dmg > 20);
        let en = [
            "Your skin itches badly for a moment.",
            "Wounds appear on your body!",
            "Severe wounds appear on your body!",
            "Your body is covered with painful wounds!",
        ];
        let uk = [
            "Ваша шкіра на мить сильно свербить.",
            "На вашому тілі з'являються рани!",
            "На вашому тілі з'являються тяжкі рани!",
            "Ваше тіло вкривають болісні рани!",
        ];
        match locale {
            Locale::En => en[i],
            Locale::Uk => uk[i],
        }
    }

    /// C `mcast_insects` (mcastu.c:681-694): what the hero hears of an
    /// unseen caster, `you` C `You_hear`'s opening: nothing she sees came
    /// (`came` none), or one or more came.
    pub fn insects_heard(you: &str, snakes: bool, came: Option<bool>, locale: Locale) -> String {
        let (what, one) = insects_words(snakes, locale);
        match (locale, came) {
            (Locale::En, None) => format!("{you} someone summoning {what}."),
            (Locale::En, Some(single)) => format!(
                "{you} someone summoning something, and {} {}.",
                if single { one } else { what },
                if single { "appears" } else { "appear" }
            ),
            (Locale::Uk, None) => format!("{you}, як хтось скликає {what}."),
            (Locale::Uk, Some(single)) => format!(
                "{you}, як хтось щось скликає, і з'являється {}.",
                if single { one } else { what }
            ),
        }
    }

    /// C `mcast_insects` (mcastu.c:696): "%s %s." when deaf, one or more
    /// came.
    pub fn insects_appear(snakes: bool, single: bool, locale: Locale) -> String {
        let (what, one) = insects_words(snakes, locale);
        match locale {
            Locale::En if single => format!("{} appears.", capitalize_first(one)),
            Locale::En => format!("{} appear.", capitalize_first(what)),
            Locale::Uk => format!("З'являється {}.", if single { one } else { what }),
        }
    }

    /// C `mcast_insects` (mcastu.c:705-723): what a seen caster does.
    pub fn insects_seen(seen: InsectsSeen, who: &str, snakes: bool, locale: Locale) -> String {
        let what = match (locale, snakes) {
            (Locale::En, true) => "snakes",
            (Locale::En, false) => "insects",
            (Locale::Uk, true) => "змій",
            (Locale::Uk, false) => "комах",
        };
        let fmt = match (locale, seen) {
            (Locale::En, InsectsSeen::Nothing) => {
                "%s casts at a clump of sticks, but nothing happens.%s"
            }
            (Locale::En, InsectsSeen::Sticks) => "%s transforms a clump of sticks into %s!",
            (Locale::En, InsectsSeen::Summons(SpellAim::NearYou)) => {
                "%s summons %s around a spot near you!"
            }
            (Locale::En, InsectsSeen::Summons(SpellAim::Displaced)) => {
                "%s summons %s around your displaced image!"
            }
            (Locale::En, InsectsSeen::Summons(_)) => "%s summons %s!",
            (Locale::Uk, InsectsSeen::Nothing) => {
                "%s чаклує над жмутом хмизу, але нічого не стається.%s"
            }
            (Locale::Uk, InsectsSeen::Sticks) => "%s обертає жмут хмизу на %s!",
            (Locale::Uk, InsectsSeen::Summons(SpellAim::NearYou)) => {
                "%s скликає %s навколо місця поруч із вами!"
            }
            (Locale::Uk, InsectsSeen::Summons(SpellAim::Displaced)) => {
                "%s скликає %s навколо вашого зміщеного образу!"
            }
            (Locale::Uk, InsectsSeen::Summons(_)) => "%s скликає %s!",
        };
        let what = if seen == InsectsSeen::Nothing {
            ""
        } else {
            what
        };
        sub(fmt, &[&capitalize_first(who), what])
    }

    /// C `mcast_blind_you` (mcastu.c:735): "Scales cover your %s!"
    pub fn scales_cover(eyes: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Scales cover your {eyes}!"),
            Locale::Uk => format!("Луска вкриває ваші {eyes}!"),
        }
    }

    /// C `mcast_confuse_you` (mcastu.c:784-787): "You feel %s!" with
    /// "trippier" or "trippy", or "You feel %sconfused!" with "more ".
    pub fn feel_confused(hallu: bool, old: bool, locale: Locale) -> &'static str {
        match (locale, hallu, old) {
            (Locale::En, true, true) => "You feel trippier!",
            (Locale::En, true, false) => "You feel trippy!",
            (Locale::En, false, true) => "You feel more confused!",
            (Locale::En, false, false) => "You feel confused!",
            (Locale::Uk, true, true) => "Вам ще більш психоделічно!",
            (Locale::Uk, true, false) => "Вам психоделічно!",
            (Locale::Uk, false, true) => "Ви ще більше спантеличені!",
            (Locale::Uk, false, false) => "Ви спантеличені!",
        }
    }

    /// C `make_confused` (potion.c:97): "You feel less %s now."
    pub fn less_confused_now(hallu: bool, locale: Locale) -> &'static str {
        match (locale, hallu) {
            (Locale::En, true) => "You feel less trippy now.",
            (Locale::En, false) => "You feel less confused now.",
            (Locale::Uk, true) => "Вам уже не так психоделічно.",
            (Locale::Uk, false) => "Ви вже не такі спантеличені.",
        }
    }

    /// C `make_blinded`'s `vismsg` (potion.c:258): the Eyes of the
    /// Overworld keep her sight; `dim` when it starts, `brighten` when it ends.
    pub fn vision_for_a_moment(dim: bool, hallu: bool, locale: Locale) -> &'static str {
        match (locale, dim, hallu) {
            (Locale::En, true, false) => "Your vision seems to dim for a moment but is normal now.",
            (Locale::En, true, true) => "Your vision seems to dim for a moment but is happier now.",
            (Locale::En, false, false) => {
                "Your vision seems to brighten for a moment but is normal now."
            }
            (Locale::En, false, true) => {
                "Your vision seems to brighten for a moment but is sadder now."
            }
            (Locale::Uk, true, _) => "Ваш зір ніби на мить тьмяніє, але тепер він нормальний.",
            (Locale::Uk, false, _) => "Ваш зір ніби на мить яснішає, але тепер він нормальний.",
        }
    }

    /// C `buzzmu` (mcastu.c:1003): "%s zaps you with a %s!"
    pub fn zaps_you(who: &str, flash: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} zaps you with a {flash}!"),
            Locale::Uk => format!("{} влучає у вас: {flash}!", capitalize_first(who)),
        }
    }

    /// C `rndcurse` (sit.c:577, :585): "You feel a malignant aura surround
    /// %s." with "the magic-absorbing blade" or "you".
    pub fn malignant_aura(blade: bool, locale: Locale) -> &'static str {
        match (locale, blade) {
            (Locale::En, true) => "You feel a malignant aura surround the magic-absorbing blade.",
            (Locale::En, false) => "You feel a malignant aura surround you.",
            (Locale::Uk, true) => "Ви відчуваєте, як зла аура огортає магопоглинальний клинок.",
            (Locale::Uk, false) => "Ви відчуваєте, як вас огортає зла аура.",
        }
    }
}

/// The English and Ukrainian of a [`CastLine`], first half.
fn cast_pair(line: CastLine) -> (&'static str, &'static str) {
    use CastLine::*;
    match line {
        MumbledCurse => (
            "You hear a mumbled curse.",
            "Ви чуєте пробурмотіле прокляття.",
        ),
        Flames => ("You're enveloped in flames.", "Вас огортає полум'я."),
        Frost => ("You're covered in frost.", "Вас вкриває іній."),
        Resist => ("But you resist the effects.", "Але ви опираєтеся дії."),
        Missiles => (
            "You are hit by a shower of missiles!",
            "Вас вражає злива стріл!",
        ),
        NoDeader => (
            "You seem no deader than before.",
            "Ви не мертвіші, ніж були.",
        ),
        OutOfBody => ("You have an out of body experience.", "Ви виходите з тіла."),
        Lucky => (
            "Lucky for you, it didn't work!",
            "На ваше щастя, не спрацювало!",
        ),
        DoubleTrouble => ("Double Trouble...", "Подвійна біда..."),
        FieldOfForce => ("A field of force surrounds you!", "Вас оточує силове поле!"),
        SkinItches => ("Your skin itches.", "Ваша шкіра свербить."),
        MomentarilyWeakened => ("You feel momentarily weakened.", "Ви на мить слабнете."),
        SuddenlyWeaker => ("You suddenly feel weaker!", "Ви раптом слабнете!"),
        _ => cast_pair_more(line),
    }
}

/// The English and Ukrainian of a [`CastLine`], second half.
fn cast_pair_more(line: CastLine) -> (&'static str, &'static str) {
    use CastLine::*;
    match line {
        MomentarilyDisoriented => (
            "You feel momentarily disoriented.",
            "Ви на мить втрачаєте орієнтацію.",
        ),
        StruggleBalance => (
            "You struggle to keep your balance.",
            "Ви ледве тримаєте рівновагу.",
        ),
        Reel => ("You reel...", "Вас хитає..."),
        Geyser => (
            "A sudden geyser slams into you from nowhere!",
            "Раптовий гейзер нізвідки б'є у вас!",
        ),
        FirePillar => (
            "A pillar of fire strikes all around you!",
            "Стовп вогню б'є навколо вас!",
        ),
        Lightning => (
            "A bolt of lightning strikes down at you from above!",
            "Блискавка б'є у вас згори!",
        ),
        StiffenBriefly => ("You stiffen briefly.", "Ви на мить ціпенієте."),
        FrozenInPlace => ("You are frozen in place!", "Ви застигаєте на місці!"),
        MomentarilyDizzy => ("You feel momentarily dizzy.", "У вас на мить паморочиться."),
        MonstersAware => (
            "You feel that monsters are aware of your presence.",
            "Ви відчуваєте, що чудовиська знають про вас.",
        ),
        NeedHelp => (
            "You feel as if you need some help.",
            "Вам здається, ніби вам потрібна допомога.",
        ),
        EyesTwitch => (
            "Your eyes momentarily twitch.",
            "Ваші очі на мить сіпаються.",
        ),
        _ => unreachable!("cast_pair has {line:?}"),
    }
}
