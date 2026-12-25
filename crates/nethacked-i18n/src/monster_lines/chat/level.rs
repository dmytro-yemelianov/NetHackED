//! The level's sounds (card C1: sounds.c `dosounds` and its room sounds). The English is X0's
//! tables of sounds.c, in C order; the Ukrainian follows the same index.

use nethacked_data::shop_tables::{
    BARRACKS_MSG, ORA_MSG, SHOP_MSG, SWAMP_MSG, TEMPLE_MSG, THRONE_MSG, ZOO_MSG,
};
use nethacked_types::Locale;

use crate::grammar::vtense;
use crate::Messages;

/// What the vault's sound is (sounds.c:245-274).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultSound {
    /// "someone counting gold coins." or, hallucinating, "the quarterback calling the play."
    Counting {
        /// The hero hallucinates.
        hallu: bool,
    },
    /// "someone searching."
    Searching,
    /// "the footsteps of a guard on patrol."
    Footsteps,
    /// "Ebenezer Scrooge!"
    Scrooge,
}

/// A sound the hero hears through C's `You_hear` in `dosounds`: the index is the one C draws
/// into its table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LevelSound {
    /// `fountain_msg[i]` (sounds.c:213).
    Fountain(usize),
    /// `sink_msg[i]` (sounds.c:220).
    Sink(usize),
    /// `throne_msg[0]` or `[1]`, or `[3]` hallucinating (`[2]` is a shout, not heard).
    Throne(usize),
    /// `beehive_mon_sound`: 0, 1 or 2 (hallucinating); `bonnet` when she wears a helmet.
    Beehive {
        /// C's `rn2(2) + hallu`.
        which: usize,
        /// C `uarmh`.
        bonnet: bool,
    },
    /// `zoo_msg[i]`.
    Zoo(usize),
    /// `temple_msg[i]` and the god it names.
    Temple(usize, String),
    /// `ora_msg[i]`.
    Oracle(usize),
    /// The vault's sound.
    Vault(VaultSound),
    /// `barracks_msg[i]`.
    Barracks(usize),
    /// `shop_msg[i]`.
    Shop(usize),
}

/// The Ukrainian of each `You_hear` sound, after "Ви чуєте".
fn heard_uk(sound: &LevelSound) -> String {
    use LevelSound as S;
    let s = match sound {
        S::Fountain(i) => [
            "дзюрчання води.",
            "як вода ллється на монети.",
            "плескіт наяди.",
            "автомат із газованою водою!",
        ][*i],
        S::Sink(i) => ["повільне крапання.", "булькання.", "як миють посуд!"][*i],
        S::Throne(i) => [
            "звуки придворної бесіди.",
            "стукіт скіпетра, що виносить вирок.",
        ]
        .get(*i)
        .copied()
        .unwrap_or("котів королеви Берутіель!"),
        S::Beehive { which: 0, .. } => "тихе дзижчання.",
        S::Beehive { which: 1, .. } => "сердите гудіння.",
        S::Beehive { bonnet: true, .. } => "бджіл у вашому капелюшку!",
        S::Beehive { .. } => "бджіл у вашому (неіснуючому) капелюшку!",
        S::Zoo(0) => "звук, ніби слон наступив на арахіс.",
        S::Zoo(1) => "звук, схожий на гавкіт тюленя.",
        S::Zoo(_) => "доктора Дуліттла!",
        S::Temple(0, god) => return format!("когось, хто славить {god}."),
        S::Temple(1, god) => return format!("когось, хто благає {god}."),
        S::Temple(2, _) => "як у жертву приносять тушу тварини.",
        S::Temple(..) => "пронизливе благання про пожертви.",
        S::Oracle(i) => oracle_uk(*i),
        S::Vault(v) => vault_uk(*v),
        S::Barracks(i) => barracks_uk(*i),
        S::Shop(0) => "як хтось проклинає крамничних злодіїв.",
        S::Shop(1) => "дзенькіт касового апарата.",
        S::Shop(_) => "як сперечаються Нейман і Маркус!",
    };
    s.to_string()
}

fn oracle_uk(i: usize) -> &'static str {
    match i {
        0 => "дивний вітер.",
        1 => "судомне марення.",
        2 => "хропіння змій.",
        3 => "як хтось каже: \"Годі вже бабаків!\"",
        _ => "гучне ЗОТ!",
    }
}

fn vault_uk(v: VaultSound) -> &'static str {
    match v {
        VaultSound::Counting { hallu: false } => "як хтось лічить золоті монети.",
        VaultSound::Counting { hallu: true } => "як квотербек оголошує розіграш.",
        VaultSound::Searching => "як хтось щось шукає.",
        VaultSound::Footsteps => "кроки вартового, що обходить дозором.",
        VaultSound::Scrooge => "Ебенізера Скруджа!",
    }
}

fn barracks_uk(i: usize) -> &'static str {
    match i {
        0 => "як гострять клинки.",
        1 => "гучне хропіння.",
        2 => "як кидають кості.",
        _ => "генерала Макартура!",
    }
}

/// The English of each `You_hear` sound (sounds.c's tables and literals).
fn heard_en(sound: &LevelSound) -> String {
    use LevelSound as S;
    let s = match sound {
        S::Throne(i) => THRONE_MSG[*i],
        S::Beehive { which: 0, .. } => "a low buzzing.",
        S::Beehive { which: 1, .. } => "an angry drone.",
        S::Beehive { bonnet, .. } => {
            let none = if *bonnet { "" } else { "(nonexistent) " };
            return format!("bees in your {none}bonnet!");
        }
        S::Zoo(i) => ZOO_MSG[*i],
        S::Temple(i, god) => {
            // the leading flags of `temple_msg` are skipped (sounds.c:167)
            let msg = TEMPLE_MSG[*i].trim_start_matches(|c: char| !c.is_ascii_alphabetic());
            return msg.replace("%s", god);
        }
        S::Oracle(i) => ORA_MSG[*i],
        S::Vault(VaultSound::Counting { hallu: false }) => "someone counting gold coins.",
        S::Vault(VaultSound::Counting { hallu: true }) => "the quarterback calling the play.",
        S::Vault(VaultSound::Searching) => "someone searching.",
        S::Vault(VaultSound::Footsteps) => "the footsteps of a guard on patrol.",
        S::Vault(VaultSound::Scrooge) => "Ebenezer Scrooge!",
        S::Fountain(i) => [
            "bubbling water.",
            "water falling on coins.",
            "the splashing of a naiad.",
            "a soda fountain!",
        ][*i],
        S::Sink(i) => ["a slow drip.", "a gurgling noise.", "dishes being washed!"][*i],
        S::Barracks(i) => BARRACKS_MSG[*i],
        S::Shop(i) => SHOP_MSG[*i],
    };
    s.to_string()
}

impl Messages {
    /// C `You_hear` of `dosounds` (sounds.c:49-325): the opening `you_hear` gives, then the
    /// sound.
    pub fn you_hear_sound(opening: &str, sound: &LevelSound, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{opening} {}", heard_en(sound)),
            Locale::Uk => format!("{opening} {}", heard_uk(sound)),
        }
    }

    /// sounds.c:52, `throne_msg[2]`: "Someone shouts \"Off with %s head!\"" with `uhis()`.
    pub fn off_with_head(female: bool, locale: Locale) -> String {
        match locale {
            Locale::En => THRONE_MSG[2].replace("%s", if female { "her" } else { "his" }),
            Locale::Uk => {
                let whom = if female { "їй" } else { "йому" };
                format!("Хтось кричить: \"Відрубати {whom} голову!\"")
            }
        }
    }

    /// sounds.c:235, `You1(swamp_msg[i])`: what the hero hears or smells of a swamp.
    pub fn swamp_sound(i: usize, locale: Locale) -> String {
        match (locale, i) {
            (Locale::En, _) => format!("You {}", SWAMP_MSG[i]),
            (Locale::Uk, 0) => "Ви чуєте комарів!".into(),
            (Locale::Uk, 1) => "Ви відчуваєте запах болотяного газу!".into(),
            (Locale::Uk, _) => "Ви чуєте Дональда Дака!".into(),
        }
    }

    /// sounds.c:96-108, `morgue_mon_sound`: the quiet, or the hero's hair standing up (a
    /// humanoid's hair, neck and head).
    pub fn morgue_feeling(
        i: usize,
        (hair, neck, head): (&str, &str, &str),
        locale: Locale,
    ) -> String {
        let verb = |v| vtense(Some(hair), v);
        match (locale, i) {
            (Locale::En, 0) => "You suddenly realize it is unnaturally quiet.".into(),
            (Locale::En, 1) => format!(
                "The {hair} on the back of your {neck} {} up.",
                verb("stand")
            ),
            (Locale::En, _) => format!("The {hair} on your {head} {} to stand up.", verb("seem")),
            (Locale::Uk, 0) => "Ви раптом усвідомлюєте, що тут неприродно тихо.".into(),
            (Locale::Uk, 1) => "Волосся на потилиці стає дибки.".into(),
            (Locale::Uk, _) => "Волосся на голові ніби стає дибки.".into(),
        }
    }
}
