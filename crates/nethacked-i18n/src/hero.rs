//! Hero progression and endings messages. Owned by the sim lane (M2).
use crate::Messages;
use nethacked_types::{BreathType, DoorState, Locale};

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
    ("the touch of death", "дотик смерті"),
    ("blast of fire", "вогняний подих"),
    ("blast of frost", "крижаний подих"),
];
