//! Hero progression and endings messages. Owned by the sim lane (M2).
use crate::Messages;
use nethacked_types::{BreathType, DoorState, Locale};
mod occupation;

impl Messages {
    /// C `lock.c doopen_indir`: the door did not give way.
    pub fn door_resists(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The door resists!",
            Locale::Uk => "Двері не піддаються!",
        }
    }

    /// C `lock.c doopen_indir` `pline("This door%s.", mesg)` for a door
    /// that is not closed; `Closed` reads as locked (C's `default` arm).
    pub fn this_door(state: DoorState, locale: Locale) -> &'static str {
        match (state, locale) {
            (DoorState::Broken, Locale::En) => "This door is broken.",
            (DoorState::Broken, Locale::Uk) => "Ці двері зламані.",
            (DoorState::NoDoor, Locale::En) => "This doorway has no door.",
            (DoorState::NoDoor, Locale::Uk) => "У цьому проході немає дверей.",
            (DoorState::Open, Locale::En) => "This door is already open.",
            (DoorState::Open, Locale::Uk) => "Ці двері вже відчинені.",
            (DoorState::Closed | DoorState::Locked, Locale::En) => "This door is locked.",
            (DoorState::Closed | DoorState::Locked, Locale::Uk) => "Ці двері замкнені.",
        }
    }

    /// C `lock.c doopen_indir`: `You("%s no door there.", "see")`.
    pub fn no_door_there(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You see no door there.",
            Locale::Uk => "Ви не бачите там дверей.",
        }
    }

    /// C `losehp` and `done_in_by` (end.c): `You("die...")`.
    pub fn you_die(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You die...",
            Locale::Uk => "Ви помираєте...",
        }
    }

    /// C `done` (end.c): the amulet of life saving works, in C's order.
    /// `blind` makes the medallion feel warm; `choking` adds the vomiting.
    pub fn lifesaved(blind: bool, choking: bool, locale: Locale) -> Vec<&'static str> {
        let uk = locale == Locale::Uk;
        let pick = |en, ukr| if uk { ukr } else { en };
        let mut lines = vec![pick("But wait...", "Але зачекайте...")];
        lines.push(match (blind, uk) {
            (false, false) => "Your medallion begins to glow!",
            (true, false) => "Your medallion feels warm!",
            (false, true) => "Ваш медальйон починає світитися!",
            (true, true) => "Ваш медальйон теплішає!",
        });
        if choking {
            lines.push(pick("You vomit ...", "Вас нудить ..."));
        }
        lines.push(pick(
            "You feel much better!",
            "Ви почуваєтеся значно краще!",
        ));
        lines.push(pick(
            "The medallion crumbles to dust!",
            "Медальйон розсипається на порох!",
        ));
        lines
    }

    /// C `done` (end.c): life saving does not undo a genocide.
    pub fn still_genocided(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Unfortunately you are still genocided...",
            Locale::Uk => "На жаль, вас усе ще знищено геноцидом...",
        }
    }

    /// C `end.c deaths[]` by `game_end_types` index: the killer name `done`
    /// supplies when there is none. Stored in English, as C keeps it.
    pub fn death_name(how: usize) -> &'static str {
        DEATHS.get(how).map_or("", |(en, _)| en)
    }

    /// C `topten.c formatkiller` `killed_by_prefix[]` by `game_end_types` index.
    pub fn killed_by_prefix(how: usize, locale: Locale) -> &'static str {
        const EN: [&str; 11] = [
            "killed by ",
            "choked on ",
            "poisoned by ",
            "died of ",
            "drowned in ",
            "burned by ",
            "dissolved in ",
            "crushed to death by ",
            "petrified by ",
            "turned to slime by ",
            "killed by ",
        ];
        const UK: [&str; 11] = [
            "убитий: ",
            "вдавився: ",
            "отруєний: ",
            "помер від: ",
            "утонув у: ",
            "згорів від: ",
            "розчинився в: ",
            "розчавлений: ",
            "скам'янів від: ",
            "обернений на слиз: ",
            "убитий: ",
        ];
        let table = if locale == Locale::Uk { UK } else { EN };
        table.get(how).copied().unwrap_or("")
    }

    /// A killer name as stored (English, as C keeps `svk.killer.name`) in
    /// `locale`; monster names go through [`crate::t_monster`].
    pub fn killer_name(name: &str, locale: Locale) -> String {
        if locale == Locale::En {
            return name.to_string();
        }
        let known = DEATHS.iter().chain(KILLERS).find(|(en, _)| *en == name);
        known.map_or_else(|| crate::t_monster(name, locale), |(_, uk)| uk.to_string())
    }

    /// C `zap.c flash_types[]`: the killer name of a dragon's breath.
    pub fn breath_killer(breath: BreathType) -> &'static str {
        match breath {
            BreathType::Fire => "blast of fire",
            BreathType::Cold => "blast of frost",
            BreathType::Shock => "blast of lightning",
            BreathType::Sleep => "blast of sleep gas",
            BreathType::Poison => "blast of poison gas",
            BreathType::Disintegration => "blast of disintegration",
        }
    }
}

/// C `attrib.c plusattr[]`, `minusattr[]` and `attrname[]` by `A_STR`..`A_CHA`,
/// with Ukrainian comparative adverbs, plural adjectives and nouns.
const PLUS: [(&str, &str, &str); 6] = [
    ("strong", "сильніше", "сильні"),
    ("smart", "розумніше", "розумні"),
    ("wise", "мудріше", "мудрі"),
    ("agile", "спритніше", "спритні"),
    ("tough", "витриваліше", "витривалі"),
    ("charismatic", "чарівніше", "чарівні"),
];
const MINUS: [(&str, &str, &str); 6] = [
    ("weak", "слабше", "слабкі"),
    ("stupid", "дурніше", "дурні"),
    ("foolish", "нерозважливіше", "нерозважливі"),
    ("clumsy", "незграбніше", "незграбні"),
    ("fragile", "кволіше", "кволі"),
    ("repulsive", "відразливіше", "відразливі"),
];
const ATTRNAME: [(&str, &str); 6] = [
    ("strength", "сила"),
    ("intelligence", "кмітливість"),
    ("wisdom", "мудрість"),
    ("dexterity", "спритність"),
    ("constitution", "витривалість"),
    ("charisma", "привабливість"),
];

/// C `attrib.c exertext[][]` (Int and Cha are never exercised).
const EXERTEXT: [(&str, &str, &str, &str); 6] = [
    (
        "exercising diligently",
        "exercising properly",
        "Мабуть, ви старанно тренувалися.",
        "Ви, мабуть, тренувалися не так, як слід.",
    ),
    ("", "", "", ""),
    (
        "very observant",
        "paying attention",
        "Мабуть, ви були дуже спостережливі.",
        "Ви, мабуть, були неуважні.",
    ),
    (
        "working on your reflexes",
        "working on reflexes lately",
        "Мабуть, ви працювали над рефлексами.",
        "Ви, мабуть, останнім часом не працювали над рефлексами.",
    ),
    (
        "leading a healthy life-style",
        "watching your health",
        "Мабуть, ви вели здоровий спосіб життя.",
        "Ви, мабуть, не стежили за здоров'ям.",
    ),
    ("", "", "", ""),
];

impl Messages {
    /// C `adjattrib`: `You_feel("%s%s!", very, attrstr)` after a change of
    /// attribute `attr` (`A_STR`..`A_CHA`); `very` for a change of 2 or more.
    pub fn attr_feel(attr: usize, gain: bool, very: bool, locale: Locale) -> String {
        let (en, uk, _) = if gain { PLUS[attr] } else { MINUS[attr] };
        match (locale, very) {
            (Locale::En, _) => format!("You feel {}{en}!", if very { "very " } else { "" }),
            (Locale::Uk, false) => format!("Ви почуваєтеся {uk}!"),
            (Locale::Uk, true) => format!("Ви почуваєтеся значно {uk}!"),
        }
    }

    /// C `adjattrib` when nothing changed: "You're already as strong as you
    /// can get." (`currently` when worn items hold the value back).
    pub fn attr_at_limit(attr: usize, gain: bool, currently: bool, locale: Locale) -> String {
        let (en, _, uk) = if gain { PLUS[attr] } else { MINUS[attr] };
        match locale {
            Locale::En => {
                let when = if currently { "currently" } else { "already" };
                format!("You're {when} as {en} as you can get.")
            }
            Locale::Uk => {
                let when = if currently { "зараз" } else { "вже" };
                format!("Ви {when} {uk} настільки, наскільки можливо.")
            }
        }
    }

    /// C `adjattrib`: `Your("innate %s has %s.")` when the base moved but the
    /// current value did not.
    pub fn attr_innate(attr: usize, improved: bool, locale: Locale) -> String {
        let (en, uk) = ATTRNAME[attr];
        match (locale, improved) {
            (Locale::En, true) => format!("Your innate {en} has improved."),
            (Locale::En, false) => format!("Your innate {en} has declined."),
            (Locale::Uk, true) => format!("Ваша вроджена {uk} зросла."),
            (Locale::Uk, false) => format!("Ваша вроджена {uk} зменшилася."),
        }
    }

    /// C `adjattrib`: a dunce cap keeps Int and Wis where they are.
    pub fn cap_constricts(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your cap constricts briefly, then relaxes again.",
            Locale::Uk => "Ваш ковпак на мить стискається, а тоді знову слабшає.",
        }
    }

    /// C `exerchk`: "You must have been %s." / "You haven't been %s." after
    /// exercise or abuse changed attribute `attr`.
    pub fn attr_exercised(attr: usize, gain: bool, locale: Locale) -> String {
        let (plus, minus, uk_plus, uk_minus) = EXERTEXT[attr];
        match (locale, gain) {
            (Locale::En, true) => format!("You must have been {plus}."),
            (Locale::En, false) => format!("You haven't been {minus}."),
            (Locale::Uk, true) => uk_plus.to_string(),
            (Locale::Uk, false) => uk_minus.to_string(),
        }
    }

    /// C `potion.c peffect_gain_ability` for a cursed potion.
    pub fn gain_ability_cursed(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Ulch!  That potion tasted foul!",
            Locale::Uk => "Фу!  Це зілля мерзенне на смак!",
        }
    }

    /// C `potion.c peffect_restore_ability`: cursed, uncursed ("good"),
    /// blessed with an unfixable trouble ("better") or without ("great").
    pub fn restore_ability(
        cursed: bool,
        blessed: bool,
        trouble: bool,
        locale: Locale,
    ) -> &'static str {
        let uk = locale == Locale::Uk;
        match (cursed, blessed, trouble, uk) {
            (true, _, _, false) => "Ulch!  This makes you feel mediocre!",
            (true, _, _, true) => "Фу!  Від цього ви почуваєтеся посередньо!",
            (false, false, _, false) => "Wow!  This makes you feel good!",
            (false, false, _, true) => "Ого!  Від цього вам добре!",
            (false, true, true, false) => "Wow!  This makes you feel better!",
            (false, true, true, true) => "Ого!  Від цього вам краще!",
            (false, true, false, false) => "Wow!  This makes you feel great!",
            (false, true, false, true) => "Ого!  Від цього вам чудово!",
        }
    }
}

impl Messages {
    /// C `exper.c pluslvl(FALSE)`: `You_feel("more experienced.")`.
    pub fn more_experienced(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel more experienced.",
            Locale::Uk => "Ви почуваєтеся досвідченішими.",
        }
    }

    /// C `exper.c pluslvl`: "Welcome %sto experience level %d." (`back`
    /// when the hero had reached the level before).
    pub fn welcome_level(back: bool, level: u32, locale: Locale) -> String {
        match (locale, back) {
            (Locale::En, false) => format!("Welcome to experience level {level}."),
            (Locale::En, true) => format!("Welcome back to experience level {level}."),
            (Locale::Uk, false) => format!("Ласкаво просимо на рівень досвіду {level}."),
            (Locale::Uk, true) => format!("З поверненням на рівень досвіду {level}."),
        }
    }

    /// C `exper.c losexp`: `pline("%s level %d.", Goodbye(), u.ulevel)` with
    /// `role.c Goodbye()` for the hero's role.
    pub fn goodbye_level(role: &str, level: u32, locale: Locale) -> String {
        let word = match (role, locale) {
            ("Knight", Locale::En) => "Fare thee well",
            ("Knight", Locale::Uk) => "Бувай здоров",
            ("Samurai", _) => "Sayonara",
            ("Tourist", _) => "Aloha",
            ("Valkyrie", _) => "Farvel",
            (_, Locale::En) => "Goodbye",
            (_, Locale::Uk) => "Прощавай",
        };
        match locale {
            Locale::En => format!("{word} level {level}."),
            Locale::Uk => format!("{word}, рівню {level}."),
        }
    }

    /// C `attrib.c adjabil`: `You_feel("%s!", word)`, or "You feel less
    /// %s!" when an ability without a loss word goes.
    pub fn ability_feel(word: &str, less: bool, locale: Locale) -> String {
        let uk = ABILITY_WORDS.iter().find(|(en, _)| *en == word);
        match (locale, less, uk) {
            (Locale::Uk, false, Some((_, uk))) => format!("Ви почуваєтеся {uk}!"),
            (Locale::Uk, true, Some((_, uk))) => format!("Ви почуваєтеся менш {uk}!"),
            (_, false, _) => format!("You feel {word}!"),
            (_, true, _) => format!("You feel less {word}!"),
        }
    }

    /// C `potion.c peffect_gain_level`, cursed: `You("rise up, through the
    /// %s!", ceiling(u.ux, u.uy))` with the plain "ceiling".
    pub fn rise_through_ceiling(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You rise up, through the ceiling!",
            Locale::Uk => "Ви здіймаєтеся вгору крізь стелю!",
        }
    }

    /// C `potion.c peffect_gain_level`, cursed, when the hero cannot rise.
    pub fn uneasy_feeling(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have an uneasy feeling.",
            Locale::Uk => "Вас охоплює тривожне відчуття.",
        }
    }
}

/// The hero's turn (C allmain.c moveloop_core, regen_hp, regen_pw; hack.c
/// overexert_hp; pickup.c encumber_msg).
impl Messages {
    /// C `regen_hp`: `interrupt_multi("You are in full health.")`.
    pub fn full_health(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are in full health.",
            Locale::Uk => "Ви цілком здорові.",
        }
    }

    /// C `regen_pw`: `interrupt_multi("You feel full of energy.")`.
    pub fn full_of_energy(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel full of energy.",
            Locale::Uk => "Ви сповнені енергії.",
        }
    }

    /// C `overexert_hp` at 1 HP: `You("pass out from exertion!")`.
    pub fn pass_out_from_exertion(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You pass out from exertion!",
            Locale::Uk => "Ви знепритомнієте від перенапруження!",
        }
    }

    /// C `encumber_msg`: the report of a new burden `newcap` (0
    /// unencumbered .. 5 overloaded), `heavier` than the last one or not;
    /// `None` when C says nothing. `stagger()` is the plain "stagger".
    pub fn encumbrance(newcap: usize, heavier: bool, locale: Locale) -> Option<&'static str> {
        let i = match (heavier, newcap) {
            (true, 1..=4) => newcap - 1,
            (true, _) => 4,
            (false, 0..=3) => newcap + 5,
            (false, _) => return None,
        };
        let (en, uk) = ENCUMBER[i];
        Some(if locale == Locale::Uk { uk } else { en })
    }
}

/// C `pickup.c encumber_msg`: heavier to burdened .. overtaxed, can't even
/// move, then lighter to unencumbered .. strained; with Ukrainian.
const ENCUMBER: [(&str, &str); 9] = [
    (
        "Your movements are slowed slightly because of your load.",
        "Ноша трохи сповільнює ваші рухи.",
    ),
    (
        "You rebalance your load.  Movement is difficult.",
        "Ви перерозподіляєте ношу.  Рухатися важко.",
    ),
    (
        "You stagger under your heavy load.  Movement is very hard.",
        "Ви хитаєтеся під важкою ношею.  Рухатися дуже важко.",
    ),
    (
        "You can barely move a handspan with this load!",
        "З такою ношею ви ледве можете зрушити на п'ядь!",
    ),
    (
        "You can't even move a handspan with this load!",
        "З такою ношею ви не можете зрушити навіть на п'ядь!",
    ),
    (
        "Your movements are now unencumbered.",
        "Тепер ніщо не сковує ваших рухів.",
    ),
    (
        "Your movements are only slowed slightly by your load.",
        "Ноша лише трохи сповільнює ваші рухи.",
    ),
    (
        "You rebalance your load.  Movement is still difficult.",
        "Ви перерозподіляєте ношу.  Рухатися досі важко.",
    ),
    (
        "You stagger under your load.  Movement is still very hard.",
        "Ви хитаєтеся під ношею.  Рухатися досі дуже важко.",
    ),
];

/// The gain and loss words of C `attrib.c *_abil[]`, in Ukrainian.
const ABILITY_WORDS: &[(&str, &str)] = &[
    ("stealthy", "непомітними"),
    ("quick", "швидкими"),
    ("slow", "повільними"),
    ("healthy", "здоровими"),
    ("hardy", "витривалими"),
    ("sensitive", "чутливими"),
    ("perceptive", "проникливими"),
    ("unaware", "неуважними"),
    ("cool", "прохолодними"),
    ("warmer", "теплішими"),
    ("warm", "теплими"),
    ("cooler", "прохолоднішими"),
    ("insulated", "ізольованими"),
    ("conductive", "струмопровідними"),
    ("controlled", "зібраними"),
    ("uncontrolled", "розгубленими"),
    ("awake", "бадьорими"),
    ("tired", "втомленими"),
];

/// C `deaths[]` (end.c) with their Ukrainian names.
const DEATHS: &[(&str, &str)] = &[
    ("died", "помер"),
    ("choked", "вдавився"),
    ("poisoned", "отруєний"),
    ("starvation", "голод"),
    ("drowning", "утоплення"),
    ("burning", "вогонь"),
    (
        "dissolving under the heat and pressure",
        "розчинення від жару й тиску",
    ),
    ("crushed", "розчавлений"),
    ("turned to stone", "скам'янів"),
    ("turned into slime", "обернувся на слиз"),
    ("genocided", "знищений геноцидом"),
    ("panic", "паніка"),
    ("trickery", "шахрайство"),
    ("quit", "вийшов із гри"),
    ("escaped", "утік"),
    ("ascended", "вознісся"),
];

/// Other C killer names the sim stores, with their Ukrainian names.
const KILLERS: &[(&str, &str)] = &[
    ("killed by petrification", "загинув від скам'яніння"),
    ("turned into green slime", "обернувся на зелений слиз"),
    ("exhaustion", "виснаження"),
    (
        "quit while already on Charon's boat",
        "вийшов із гри вже в човні Харона",
    ),
    ("exploding wand", "вибух чарівної палички"),
    ("magical explosion", "магічний вибух"),
    ("life drainage", "висмоктування життя"),
    ("terminal frailty", "смертельна кволість"),
    ("the touch of death", "дотик смерті"),
    ("blast of fire", "вогняний подих"),
    ("blast of frost", "крижаний подих"),
];
