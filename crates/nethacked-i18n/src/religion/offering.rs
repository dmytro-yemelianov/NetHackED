//! What an offering brings (pray.c `offer_corpse` and its helpers, attrib.c `uchangealign`).

use nethacked_types::Alignment;

use crate::monnam::{a_monnam, unseen_monster, MonsterView};
use crate::{Locale, Messages};

/// A line of a sacrifice that takes no words from the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferLine {
    SproutsWings,
    PuffsUp,
    DancingParticles,
    Disappears,
    FlashOfLight,
    PlumeOfSmoke,
    BurstOfFlame,
    SatisfyingIdea,
    InfamousOffense,
    BloodCoversAltar,
    BloodFloodsAltar,
    CloudDissipates,
    BloodCoagulates,
    Terrified,
    RepayLoyalty,
    OnTheRightPath,
    GodsSeemTall,
    Inadequacy,
    PartiallyAbsolved,
    NotLikeYouAndI,
    HopefulFeeling,
    FriedOnions,
    Reconciliation,
    NewDirection,
    SuddenNewDirection,
    CannotSacrificeThat,
}

impl OfferLine {
    /// The line in `locale`.
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = match self {
            Self::SproutsWings
            | Self::PuffsUp
            | Self::DancingParticles
            | Self::Disappears
            | Self::FlashOfLight
            | Self::PlumeOfSmoke
            | Self::BurstOfFlame => self.consumed(),
            Self::SatisfyingIdea
            | Self::InfamousOffense
            | Self::BloodCoversAltar
            | Self::BloodFloodsAltar
            | Self::CloudDissipates
            | Self::BloodCoagulates
            | Self::Terrified
            | Self::RepayLoyalty => self.own_race(),
            _ => self.answered(),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// `consume_offering`.
    fn consumed(self) -> (&'static str, &'static str) {
        match self {
            Self::SproutsWings => (
                "Your sacrifice sprouts wings and a propeller and roars away!",
                "Ваша жертва відрощує крила й пропелер і з ревом відлітає!",
            ),
            Self::PuffsUp => (
                "Your sacrifice puffs up, swelling bigger and bigger, and pops!",
                "Ваша жертва надимається, росте й росте, і лускає!",
            ),
            Self::DancingParticles => (
                "Your sacrifice collapses into a cloud of dancing particles and fades away!",
                "Ваша жертва розсипається хмарою танцівливих часток і тане!",
            ),
            Self::Disappears => ("Your sacrifice disappears!", "Ваша жертва зникає!"),
            Self::FlashOfLight => (
                "Your sacrifice is consumed in a flash of light!",
                "Вашу жертву поглинає спалах світла!",
            ),
            Self::PlumeOfSmoke => (
                "Your sacrifice is consumed in a plume of smoke!",
                "Вашу жертву поглинає клуб диму!",
            ),
            _ => (
                "Your sacrifice is consumed in a burst of flame!",
                "Вашу жертву поглинає спалах полум'я!",
            ),
        }
    }

    /// `sacrifice_your_race`, and the former pet of `offer_corpse`.
    fn own_race(self) -> (&'static str, &'static str) {
        match self {
            Self::SatisfyingIdea => (
                "You find the idea very satisfying.",
                "Ця думка вас дуже тішить.",
            ),
            Self::InfamousOffense => (
                "You'll regret this infamous offense!",
                "Ви пошкодуєте про цей ганебний злочин!",
            ),
            Self::BloodCoversAltar => ("The blood covers the altar!", "Кров вкриває вівтар!"),
            Self::BloodFloodsAltar => (
                "The blood floods the altar, which vanishes in a black cloud!",
                "Кров заливає вівтар, і він зникає в чорній хмарі!",
            ),
            Self::CloudDissipates => ("The cloud dissipates.", "Хмара розвіюється."),
            Self::BloodCoagulates => ("The blood coagulates.", "Кров зсідається."),
            Self::Terrified => (
                "You are terrified, and unable to move.",
                "Вас охоплює жах, і ви не можете поворухнутися.",
            ),
            _ => (
                "So this is how you repay loyalty?",
                "То ось як ви віддячуєте за вірність?",
            ),
        }
    }

    /// The god's answer, and the hero's change of god.
    fn answered(self) -> (&'static str, &'static str) {
        match self {
            Self::OnTheRightPath => (
                "You feel you are thoroughly on the right path.",
                "Ви відчуваєте, що йдете цілком правильним шляхом.",
            ),
            Self::GodsSeemTall => ("The gods seem tall.", "Боги здаються високими."),
            Self::Inadequacy => (
                "You have a feeling of inadequacy.",
                "Ви відчуваєте, що цього замало.",
            ),
            Self::PartiallyAbsolved => (
                "You feel partially absolved.",
                "Ви відчуваєте, що частину гріхів вам відпущено.",
            ),
            Self::NotLikeYouAndI => (
                "You realize that the gods are not like you and I.",
                "Ви усвідомлюєте, що боги не такі, як ми з вами.",
            ),
            Self::HopefulFeeling => ("You have a hopeful feeling.", "У вас з'являється надія."),
            Self::FriedOnions => (
                "Overall, there is a smell of fried onions.",
                "Загалом пахне смаженою цибулею.",
            ),
            Self::Reconciliation => (
                "You have a feeling of reconciliation.",
                "Ви відчуваєте примирення.",
            ),
            Self::NewDirection => (
                "You have a sense of a new direction.",
                "Ви відчуваєте новий напрям.",
            ),
            Self::SuddenNewDirection => (
                "You have a sudden sense of a new direction.",
                "Ви раптом відчуваєте новий напрям.",
            ),
            _ => (
                "You can't sacrifice that!",
                "Цього не можна принести в жертву!",
            ),
        }
    }
}

/// How the god of an altar takes a hero of another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rite {
    /// "You have a strong feeling that %s is angry..."
    Angry,
    Accepts,
    Rejects,
    PowerGrows,
    PowerShrinks,
}

impl Messages {
    /// C `dosacrifice` off an altar; `over` for a hero who levitates or flies.
    pub fn not_at_an_altar(over: bool, locale: Locale) -> &'static str {
        match (locale, over) {
            (Locale::En, true) => "You are not over an altar.",
            (Locale::En, false) => "You are not on an altar.",
            (Locale::Uk, true) => "Ви не над вівтарем.",
            (Locale::Uk, false) => "Ви не стоїте на вівтарі.",
        }
    }

    /// C `offer_different_alignment_altar`'s lines of one god.
    pub fn rite(god: &str, what: Rite, locale: Locale) -> String {
        match (locale, what) {
            (Locale::En, Rite::Angry) => {
                format!("You have a strong feeling that {god} is angry...")
            }
            (Locale::En, Rite::Accepts) => format!("{god} accepts your allegiance."),
            (Locale::En, Rite::Rejects) => format!("{god} rejects your sacrifice!"),
            (Locale::En, Rite::PowerGrows) => format!("You feel the power of {god} increase."),
            (Locale::En, Rite::PowerShrinks) => {
                format!("Unluckily, you feel the power of {god} decrease.")
            }
            (Locale::Uk, Rite::Angry) => format!("Ви гостро відчуваєте гнів божества {god}..."),
            (Locale::Uk, Rite::Accepts) => format!("{god} приймає вашу вірність."),
            (Locale::Uk, Rite::Rejects) => format!("{god} відкидає вашу жертву!"),
            (Locale::Uk, Rite::PowerGrows) => {
                format!("Ви відчуваєте, як зростає сила божества {god}.")
            }
            (Locale::Uk, Rite::PowerShrinks) => {
                format!("На жаль, ви відчуваєте, як меншає сила божества {god}.")
            }
        }
    }

    /// C `offer_different_alignment_altar`: the hero's god and the altar's.
    pub fn sense_a_conflict(ours: &str, theirs: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You sense a conflict between {ours} and {theirs}."),
            Locale::Uk => format!("Ви відчуваєте суперечку між божествами {ours} та {theirs}."),
        }
    }

    /// The altar takes the color of its new god.
    // C: pray.c offer_different_alignment_altar
    pub fn altar_glows(new: Alignment, locale: Locale) -> &'static str {
        match (locale, new) {
            (Locale::En, Alignment::Lawful) => "The altar glows white.",
            (Locale::En, Alignment::Neutral) => "The altar glows gray.",
            (Locale::En, _) => "The altar glows black.",
            (Locale::Uk, Alignment::Lawful) => "Вівтар світиться білим.",
            (Locale::Uk, Alignment::Neutral) => "Вівтар світиться сірим.",
            (Locale::Uk, _) => "Вівтар світиться чорним.",
        }
    }

    /// C `sacrifice_your_race` on a lawful or neutral altar; `race` is C's `urace.adj`.
    pub fn altar_is_stained(race: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The altar is stained with {race} blood."),
            Locale::Uk => {
                let blood = match race {
                    "human" => "людською",
                    "elven" => "ельфійською",
                    "dwarven" => "дворфською",
                    "gnomish" => "гномською",
                    _ => "орчою",
                };
                format!("Вівтар заплямовано {blood} кров'ю.")
            }
        }
    }

    /// C `sacrifice_your_race`: the demon it brings, a nameless dread when she cannot tell it.
    pub fn have_summoned(demon: &MonsterView, locale: Locale) -> String {
        let name = a_monnam(demon, locale);
        let unseen = name == unseen_monster(locale);
        match (locale, unseen) {
            (Locale::En, true) => "You have summoned something dreadful!".into(),
            (Locale::En, false) => format!("You have summoned {name}!"),
            (Locale::Uk, true) => "Ви викликаєте щось жахливе!".into(),
            (Locale::Uk, false) => format!("Ви викликаєте: {name}!"),
        }
    }

    /// C `eval_offering`: a unicorn on the altar of its own alignment.
    pub fn insult_to(align: Alignment, locale: Locale) -> &'static str {
        match (locale, align) {
            (Locale::En, Alignment::Chaotic) => "Such an action is an insult to chaos!",
            (Locale::En, Alignment::Neutral) => "Such an action is an insult to balance!",
            (Locale::En, _) => "Such an action is an insult to law!",
            (Locale::Uk, Alignment::Chaotic) => "Такий вчинок ображає хаос!",
            (Locale::Uk, Alignment::Neutral) => "Такий вчинок ображає рівновагу!",
            (Locale::Uk, _) => "Такий вчинок ображає закон!",
        }
    }

    /// C `eval_offering`: a unicorn of another alignment, on her own altar.
    pub fn appropriately(align: Alignment, locale: Locale) -> &'static str {
        match (locale, align) {
            (Locale::En, Alignment::Lawful) => "You feel appropriately lawful.",
            (Locale::En, Alignment::Neutral) => "You feel appropriately neutral.",
            (Locale::En, Alignment::Chaotic) => "You feel appropriately chaotic.",
            (Locale::En, Alignment::Unaligned) => "You feel appropriately unaligned.",
            (Locale::Uk, Alignment::Lawful) => "Ви почуваєтеся належно законними.",
            (Locale::Uk, Alignment::Neutral) => "Ви почуваєтеся належно нейтральними.",
            (Locale::Uk, Alignment::Chaotic) => "Ви почуваєтеся належно хаотичними.",
            (Locale::Uk, Alignment::Unaligned) => "Ви почуваєтеся належно позбавленими віри.",
        }
    }

    /// C `offer_corpse`: an angry god is appeased, `wholly` or a little.
    pub fn god_is_mollified(god: &str, wholly: bool, hallu: bool, locale: Locale) -> String {
        match (locale, wholly, hallu) {
            (Locale::En, true, true) => format!("{god} seems cosmic (not a new fact)."),
            (Locale::En, true, false) => format!("{god} seems mollified."),
            (Locale::En, false, true) => format!("{god} seems groovy."),
            (Locale::En, false, false) => format!("{god} seems slightly mollified."),
            (Locale::Uk, true, true) => format!("{god} здається космічним (це не новина)."),
            (Locale::Uk, true, false) => format!("{god} здається вмиротвореним."),
            (Locale::Uk, false, true) => format!("{god} здається кльовим."),
            (Locale::Uk, false, false) => format!("{god} здається трохи вмиротвореним."),
        }
    }

    /// C `offer_corpse`: her luck grew. `foot` is the word for one of her feet, `feet` for both.
    pub fn four_leaf_clover(
        blind: bool,
        hallu: bool,
        (foot, feet): (&str, &str),
        locale: Locale,
    ) -> String {
        match (locale, blind, hallu) {
            (Locale::En, true, _) => format!("You think something brushed your {foot}."),
            (Locale::En, false, true) => {
                format!("You see crabgrass at your {feet}.  A funny thing in a dungeon.")
            }
            (Locale::En, false, false) => {
                format!("You glimpse a four-leaf clover at your {feet}.")
            }
            (Locale::Uk, true, _) => "Вам здається, ніби щось торкнулося вашої ноги.".into(),
            (Locale::Uk, false, true) => {
                "Ви бачите біля своїх ніг бур'ян.  Дивна річ у підземеллі.".into()
            }
            (Locale::Uk, false, false) => {
                "Ви помічаєте біля своїх ніг чотирилисту конюшину.".into()
            }
        }
    }

    /// C `rider_corpse_revival`: "attempted acquisition" from afar, else a touch.
    // C: pickup.c rider_corpse_revival
    pub fn corpse_suddenly_moves(remotely: bool, locale: Locale) -> &'static str {
        match (locale, remotely) {
            (Locale::En, true) => "At your attempted acquisition, the corpse suddenly moves...",
            (Locale::En, false) => "At your touch, the corpse suddenly moves...",
            (Locale::Uk, true) => "Від вашої спроби забрати труп він раптом ворушиться...",
            (Locale::Uk, false) => "Від вашого дотику труп раптом ворушиться...",
        }
    }

    /// C `give_spell`: a spell she did not know is hers, under `letter`.
    pub fn divine_knowledge(spell: &str, letter: char, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("Divine knowledge of {spell} fills your mind!  Spell '{letter}'.")
            }
            Locale::Uk => {
                format!("Ваш розум сповнює божественне знання: {spell}!  Закляття '{letter}'.")
            }
        }
    }

    /// C `give_spell`: one she knew is fresh again; `forgotten` was "restored".
    pub fn spell_knowledge_renewed(
        spell: &str,
        letter: char,
        forgotten: bool,
        locale: Locale,
    ) -> String {
        match (locale, forgotten) {
            (Locale::En, true) => {
                format!("Your knowledge of spell '{letter}' - {spell} is restored.")
            }
            (Locale::En, false) => {
                format!("Your knowledge of spell '{letter}' - {spell} is refreshed.")
            }
            (Locale::Uk, true) => {
                format!("Ваше знання закляття '{letter}' - {spell} відновлено.")
            }
            (Locale::Uk, false) => {
                format!("Ваше знання закляття '{letter}' - {spell} освіжено.")
            }
        }
    }
}

/// How `#turn` fails or begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turning {
    /// She cannot chant: `strangled`, or a form without a voice.
    Speechless {
        strangled: bool,
    },
    Ignored,
    Chanting,
}

impl Messages {
    /// C `doturn` of a hero who is neither priest nor knight.
    pub fn cannot_turn_undead(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You don't know how to turn undead!",
            Locale::Uk => "Ви не знаєте, як відвертати нежить!",
        }
    }

    /// C `doturn`: calling upon `god`.
    pub fn turning(god: &str, how: Turning, locale: Locale) -> String {
        match (locale, how) {
            (Locale::En, Turning::Speechless { strangled }) => {
                let able = match strangled {
                    true => "not able to call",
                    false => "incapable of calling",
                };
                format!("You are {able} upon {god} to turn aside evilness.")
            }
            (Locale::En, Turning::Ignored) => {
                format!("For some reason, {god} seems to ignore you.")
            }
            (Locale::En, Turning::Chanting) => {
                format!("Calling upon {god}, you chant an arcane formula.")
            }
            (Locale::Uk, Turning::Speechless { .. }) => {
                format!("Ви не в змозі закликати божество {god}, щоб відвернути зло.")
            }
            (Locale::Uk, Turning::Ignored) => format!("{god} чомусь вас ігнорує."),
            (Locale::Uk, Turning::Chanting) => {
                format!("Закликаючи божество {god}, ви проказуєте таємну формулу.")
            }
        }
    }

    /// C `maybe_turn_mon_iter` of a confused hero.
    pub fn voice_falters(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Unfortunately, your voice falters.",
            Locale::Uk => "На жаль, ваш голос зривається.",
        }
    }
}
