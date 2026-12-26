//! The end of the game (C end.c done, done_in_by, really_done; topten.c
//! formatkiller): its lines and the killer names. Owned by the sim lane (M2).
use crate::Messages;
use nethacked_types::Locale;

impl Messages {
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

    /// C `really_done` (end.c): a death on the first move,
    /// `pline("Do not pass Go.  Do not collect 200 %s.", currency(200L))`.
    pub fn do_not_pass_go(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Do not pass Go.  Do not collect 200 zorkmids.",
            Locale::Uk => "Не проходьте «Старт».  Не отримуйте 200 зоркмідів.",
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
        // C done_in_by's ghost and priest forms ("the ghost of X", "priest of Mitra").
        if let Some(who) = name.strip_prefix("the ghost of ") {
            return format!("привид {who}");
        }
        let gods = [
            ("priest of ", "жрець "),
            ("priestess of ", "жриця "),
            ("the wrath of ", "гнів божества "),
        ];
        for (en, uk) in gods {
            if let Some(god) = name.strip_prefix(en) {
                return format!("{uk}{god}");
            }
        }
        let known = DEATHS.iter().chain(KILLERS).find(|(en, _)| *en == name);
        if let Some((_, uk)) = known {
            return uk.to_string();
        }
        if let Some(uk) = super::killers::composite_uk(name) {
            return uk;
        }
        // a monster, else an object ("an aklys") as `killer_xname` names it
        let monster = crate::t_monster(name, locale);
        if monster != name {
            return monster;
        }
        let object = super::killers::object_uk(name);
        if object == super::killers::bare(name) {
            name.to_string()
        } else {
            object
        }
    }

    /// C `savelife` (end.c:753): the monster that held the life-saved hero
    /// lets her go.
    pub fn savelife_releases_you(mon: &crate::monnam::MonsterView, locale: Locale) -> String {
        let who = crate::monnam::monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} releases you."),
            Locale::Uk => format!("{who} відпускає вас."),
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
    (
        "killed while stuck in creature form",
        "загинув, не змігши вийти з чужої подоби",
    ),
    ("genocidal confusion", "геноцидне сум'яття"),
    ("imperious order", "владний наказ"),
    ("contaminated potion", "забруднене зілля"),
    ("mildly contaminated potion", "трохи забруднене зілля"),
    ("contaminated tap water", "забруднена вода з-під крана"),
    (
        "mildly contaminated tap water",
        "трохи забруднена вода з-під крана",
    ),
    ("potion of holy water", "зілля святої води"),
    ("quaffing a burning potion of oil", "пиття запаленої олії"),
    ("potion of unholy water", "зілля нечестивої води"),
    ("slimicide", "винищення слизу"),
    ("system shock", "потрясіння тіла"),
    ("unsuccessful polymorph", "невдале перетворення"),
    ("self-genocide", "геноцид самого себе"),
    ("exhaustion", "виснаження"),
    ("overexertion", "перенапруження"),
    ("jumping out of a bear trap", "стрибок із ведмежого капкана"),
    ("tumbling down a flight of stairs", "падіння сходами вниз"),
    (
        "crunched in the head by an iron ball",
        "удар залізною кулею по голові",
    ),
    ("iron ball collision", "зіткнення із залізною кулею"),
    (
        "dragged downstairs by an iron ball",
        "залізна куля, що стягла сходами",
    ),
    (
        "leg damage from being pulled out of a bear trap",
        "ушкодження ноги при вириванні з капкана",
    ),
    (
        "quit while already on Charon's boat",
        "вийшов із гри вже в човні Харона",
    ),
    ("carnivorous bag", "зубаста торба"),
    ("quick snack", "швидкий перекус"),
    ("very rich meal", "надто багата трапеза"),
    ("rotten lump of royal jelly", "гниле маточне молочко"),
    ("acidic corpse", "їдкий труп"),
    ("acidic glob", "їдкий згусток"),
    ("poisonous corpse", "отруйний труп"),
    ("poisonous glob", "отруйний згусток"),
    ("cadaver", "мертвечина"),
    ("rotted glob", "гнилий згусток"),
    ("exploding wand", "вибух чарівної палички"),
    ("exploding ring", "вибух персня"),
    ("exploding crystal ball", "вибух кришталевої кулі"),
    ("alchemic blast", "алхімічний вибух"),
    ("wand", "чарівна паличка"),
    ("psychic blast", "психічний удар"),
    ("magical explosion", "магічний вибух"),
    ("anti-magic implosion", "антимагічне стискання"),
    ("bear trap", "капкан"),
    ("falling rock", "каменепад"),
    ("tower of flame", "вогняний стовп"),
    ("boiling water", "окріп"),
    ("rusting away", "іржавіння"),
    ("explosion", "вибух"),
    ("Moloch's indifference", "байдужість Молоха"),
    ("life drainage", "висмоктування життя"),
    ("terminal frailty", "смертельна кволість"),
    ("the touch of death", "дотик смерті"),
    ("arrow", "стріла"),
    ("little dart", "маленький дротик"),
    ("blast of fire", "вогняний подих"),
    ("blast of frost", "крижаний подих"),
    ("blast of lightning", "блискавичний подих"),
    ("blast of sleep gas", "подих сонного газу"),
    ("blast of poison gas", "подих отруйного газу"),
    ("blast of disintegration", "подих дезінтеграції"),
    ("intelligence drain", "висмоктування розуму"),
    ("brainlessness", "безмозкість"),
    ("strangulation", "удушення"),
    ("elementary physics", "елементарна фізика"),
    ("boomerang", "бумеранг"),
    ("gas cloud", "хмара газу"),
    ("cloud of poison gas", "хмара отруйного газу"),
    ("poisoned needle", "отруєна голка"),
    ("electric shock", "удар струмом"),
    ("falling object", "предмет, що падає"),
    ("colliding with the ceiling", "зіткнення зі стелею"),
    (
        "contact-poisoned spellbook",
        "книга заклять, отруєна на дотик",
    ),
    ("exploding rune", "руна, що вибухає"),
    ("committed suicide", "вчинив самогубство"),
    ("went to heaven prematurely", "передчасно вирушив на небеса"),
    ("falling down a mine shaft", "падіння в шахту"),
    (
        "teleported out of the dungeon and fell to his death",
        "телепортувався з підземелля й розбився",
    ),
    (
        "teleported out of the dungeon and fell to her death",
        "телепортувалася з підземелля й розбилася",
    ),
    ("dangerous winds", "небезпечні вітри"),
    ("riding accident", "нещасний випадок під час їзди верхи"),
    ("falling off a ladder", "падіння з драбини"),
    ("squished under a boulder", "розчавлений валуном"),
    ("rusting away", "іржавіння"),
    ("molten lava", "розплавлена лава"),
    ("deep water", "глибока вода"),
    ("limitless water", "безмежна вода"),
    ("pool of water", "водойма"),
    ("shallow sea", "мілке море"),
    ("swamp", "болото"),
    ("pond", "ставок"),
    ("moat", "рів"),
    ("wall of water", "стіна води"),
    ("wall of lava", "стіна лави"),
    (
        "unrefrigerated sip of juice",
        "ковток соку не з холодильника",
    ),
    ("contaminated water", "отруєна вода"),
    ("sipping boiling water", "ковток окропу"),
    ("fell onto a sink", "падіння на раковину"),
    ("cursed throne", "проклятий трон"),
    ("electric chair", "електричний стілець"),
    ("acidic chair", "кислотний стілець"),
    (
        "a bad experience sitting on a throne",
        "лихий досвід сидіння на троні",
    ),
    ("sitting on an iron spike", "сидіння на залізному шипі"),
    ("sitting in lava", "сидіння в лаві"),
    ("sitting on lava", "сидіння на лаві"),
    ("falling drawbridge", "підйомний міст, що падає"),
    ("closing drawbridge", "підйомний міст, що зачиняється"),
    ("exploding drawbridge", "вибух підйомного мосту"),
    ("collapsing drawbridge", "підйомний міст, що валиться"),
    (
        "crushed to death underneath a drawbridge",
        "розчавлений підйомним мостом",
    ),
    ("fell from a drawbridge", "падіння з підйомного мосту"),
];
