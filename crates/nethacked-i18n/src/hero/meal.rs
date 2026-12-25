//! What eating says: corpses, rotten food, choking and what a meal does to the
//! hero (C eat.c). The food's names come from the engine, in the nominative.
use nethacked_types::Locale;

/// A line of eat.c that names nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MealLine {
    /// `doeat`, strangled.
    CantBreathe,
    /// `rottenfood`, hallucinating.
    Trippy,
    GoesDark,
    ConsciousAgain,
    /// `eatcorpse`.
    NotSickening,
    DiedTooLongAgo,
    StomachAcid,
    PoisonousMeal,
    UnaffectedByPoison,
    /// "very sick" if she was already.
    Sick(bool),
    RotsAway,
    LikeChicken,
    PeckEyeball,
    Glutton,
    /// `maybe_cannibal`.
    BadFeelingInside,
    Cannibal,
    /// `violated_vegetarian`.
    Guilty,
    InstantlyFatal,
    /// `cpostfx`.
    Hidden,
    /// The hallucinating hero mimics an orange.
    TemptedToMimic(bool),
    VelocityUncertain,
    SeemSlower,
    SeemFaster,
    FreakishMetamorphosis,
    BrainFood,
    TastedBland,
    GreatStuff,
    MildBuzz,
    /// `eatmupdate`.
    PreferYourself,
    RindIntact,
    /// `choke`.
    ChokeButRecover,
    StuffAndVomit,
    ChokeOverIt,
    /// `doeat`.
    RingIndigestible,
    CantEatWorn,
    /// `fprefx`.
    RottenEgg,
    TripeGood,
    TripeNotBad(bool),
    DogFood,
    ElfKibble,
    LittleGoesLongWay,
    /// `fpostfx`.
    SkipWork,
    SinisterLaughter,
    /// `eataccessory`, hallucinating.
    BodyTransparent(bool),
    /// `eatspecial`.
    JunkMail,
    Yuck(bool),
    Yum(bool),
    NeedsSalt,
    ChewingGum(bool),
    YabbaDabba,
    /// `outrumor`.
    CookieScrap,
    PityCannotRead,
    ItReads,
    /// `nh_timeout` of a resistance a meal gave.
    UnsafeFromAcid,
    UnsafeFromStoning,
}

impl MealLine {
    pub fn text(self, locale: Locale) -> &'static str {
        match locale {
            Locale::En => self.en(),
            Locale::Uk => self.uk(),
        }
    }

    fn en(self) -> &'static str {
        match self {
            MealLine::CantBreathe => "If you can't breathe air, how can you consume solids?",
            MealLine::Trippy => "You feel rather trippy.",
            MealLine::GoesDark => "Everything suddenly goes dark.",
            MealLine::ConsciousAgain => "You are conscious again.",
            MealLine::NotSickening => "It doesn't seem at all sickening, though...",
            MealLine::DiedTooLongAgo => "(It must have died too long ago to be safe to eat.)",
            MealLine::StomachAcid => "You have a very bad case of stomach acid.",
            MealLine::PoisonousMeal => "Ecch - that must have been poisonous!",
            MealLine::UnaffectedByPoison => "You seem unaffected by the poison.",
            MealLine::Sick(true) => "You feel very sick.",
            MealLine::Sick(false) => "You feel sick.",
            MealLine::RotsAway => "The corpse rots away completely.",
            MealLine::LikeChicken => "This tastes just like chicken!",
            MealLine::PeckEyeball => "You peck the eyeball with delight.",
            MealLine::Glutton => "You feel like a glutton!",
            MealLine::BadFeelingInside => "You have a bad feeling deep inside.",
            MealLine::Cannibal => "You cannibal!  You will regret this!",
            MealLine::Guilty => "You feel guilty.",
            MealLine::InstantlyFatal => "Eating that is instantly fatal.",
            MealLine::Hidden => "You feel hidden!",
            MealLine::TemptedToMimic(true) => "You can't resist the temptation to mimic an orange.",
            MealLine::TemptedToMimic(false) => {
                "You can't resist the temptation to mimic a pile of gold."
            }
            MealLine::VelocityUncertain => "Your velocity suddenly seems very uncertain!",
            MealLine::SeemSlower => "You seem slower.",
            MealLine::SeemFaster => "You seem faster.",
            MealLine::FreakishMetamorphosis => "You undergo a freakish metamorphosis.",
            MealLine::BrainFood => "Yum!  That was real brain food!",
            MealLine::TastedBland => "For some reason, that tasted bland.",
            MealLine::GreatStuff => "Oh wow!  Great stuff!",
            MealLine::MildBuzz => "You feel a mild buzz.",
            MealLine::PreferYourself => "You now prefer mimicking yourself.",
            MealLine::RindIntact => "Your rind escaped intact.",
            MealLine::ChokeButRecover => "You choke, but recover your composure.",
            MealLine::StuffAndVomit => "You stuff yourself and then vomit voluminously.",
            MealLine::ChokeOverIt => "You choke over it.",
            MealLine::RingIndigestible => "This ring is indigestible!",
            MealLine::CantEatWorn => "You can't eat something you're wearing.",
            _ => self.en_effects(),
        }
    }

    fn en_effects(self) -> &'static str {
        match self {
            MealLine::RottenEgg => "Ugh.  Rotten egg.",
            MealLine::TripeGood => "This tripe ration is surprisingly good!",
            MealLine::TripeNotBad(true) => "Tastes great!  Less filling!",
            MealLine::TripeNotBad(false) => "Mmm, tripe... not bad!",
            MealLine::DogFood => "Yak - dog food!",
            MealLine::ElfKibble => "!#?&* elf kibble!",
            MealLine::LittleGoesLongWay => "A little goes a long way.",
            MealLine::SkipWork => "\"Heigh-ho, ho-hum, I think I'll skip work today.\"",
            MealLine::SinisterLaughter => "sinister laughter as you fall asleep...",
            MealLine::BodyTransparent(true) => "Your body takes on a normal transparency...",
            MealLine::BodyTransparent(false) => "Your body takes on a strange transparency...",
            MealLine::JunkMail => "This junk mail is less than satisfying.",
            MealLine::Yuck(true) => "Yuck!",
            MealLine::Yuck(false) => "Yuck.",
            MealLine::Yum(true) => "Yum!",
            MealLine::Yum(false) => "Yum.",
            MealLine::NeedsSalt => "Needs salt...",
            MealLine::ChewingGum(true) => "Four out of five dentists agree.",
            MealLine::ChewingGum(false) => "That was pure chewing satisfaction!",
            MealLine::YabbaDabba => "Yabba-dabba delicious!",
            MealLine::CookieScrap => "This cookie has a scrap of paper inside.",
            MealLine::PityCannotRead => "What a pity that you cannot read it!",
            MealLine::ItReads => "It reads:",
            MealLine::UnsafeFromAcid => "You no longer feel safe from acid.",
            MealLine::UnsafeFromStoning => "You no longer feel secure from petrification.",
            _ => "",
        }
    }

    fn uk(self) -> &'static str {
        match self {
            MealLine::CantBreathe => "Якщо ви не можете дихати, як ви проковтнете тверде?",
            MealLine::Trippy => "Вас неабияк пре.",
            MealLine::GoesDark => "Раптом усе темніє.",
            MealLine::ConsciousAgain => "Ви знову при тямі.",
            MealLine::NotSickening => "Утім, вас від цього зовсім не нудить...",
            MealLine::DiedTooLongAgo => "(Мабуть, надто давно вмерло, щоб це було безпечно їсти.)",
            MealLine::StomachAcid => "У вас дуже сильна печія.",
            MealLine::PoisonousMeal => "Фе, це, мабуть, було отруйне!",
            MealLine::UnaffectedByPoison => "Отрута на вас, здається, не діє.",
            MealLine::Sick(true) => "Вам дуже зле.",
            MealLine::Sick(false) => "Вам зле.",
            MealLine::RotsAway => "Труп повністю зотліває.",
            MealLine::LikeChicken => "На смак точнісінько як курка!",
            MealLine::PeckEyeball => "Ви із задоволенням клюєте очне яблуко.",
            MealLine::Glutton => "Ви почуваєтеся ненажерою!",
            MealLine::BadFeelingInside => "Глибоко всередині у вас погане передчуття.",
            MealLine::Cannibal => "Це канібалізм!  Ви про це пошкодуєте!",
            MealLine::Guilty => "Ви відчуваєте провину.",
            MealLine::InstantlyFatal => "Їсти таке смертельно, і то миттєво.",
            MealLine::Hidden => "Ви відчуваєте, що вас не видно!",
            MealLine::TemptedToMimic(true) => "Ви не можете встояти перед спокусою вдати апельсин.",
            MealLine::TemptedToMimic(false) => {
                "Ви не можете встояти перед спокусою вдати купу золота."
            }
            MealLine::VelocityUncertain => "Ваша швидкість раптом здається дуже невизначеною!",
            MealLine::SeemSlower => "Здається, ви сповільнилися.",
            MealLine::SeemFaster => "Здається, ви пришвидшилися.",
            MealLine::FreakishMetamorphosis => "Ви зазнаєте химерної метаморфози.",
            MealLine::BrainFood => "Ням!  Справжня їжа для мозку!",
            MealLine::TastedBland => "Чомусь на смак це було прісно.",
            MealLine::GreatStuff => "Ого!  Оце так штука!",
            MealLine::MildBuzz => "Ви відчуваєте легке дзижчання.",
            MealLine::PreferYourself => "Тепер ви воліли б удавати себе.",
            MealLine::RindIntact => "Ваша шкірка вціліла.",
            MealLine::ChokeButRecover => "Ви давитеся, але опановуєте себе.",
            MealLine::StuffAndVomit => "Ви об'їдаєтеся, а тоді рясно блюєте.",
            MealLine::ChokeOverIt => "Ви цим давитеся.",
            MealLine::RingIndigestible => "Цей перстень неможливо перетравити!",
            MealLine::CantEatWorn => "Ви не можете їсти те, що на вас надягнуте.",
            _ => self.uk_effects(),
        }
    }

    fn uk_effects(self) -> &'static str {
        match self {
            MealLine::RottenEgg => "Фу.  Тухле яйце.",
            MealLine::TripeGood => "Цей пайок із тельбухів напрочуд смачний!",
            MealLine::TripeNotBad(true) => "Смакує чудово!  Калорій менше!",
            MealLine::TripeNotBad(false) => "Ммм, тельбухи... непогано!",
            MealLine::DogFood => "Бе, собача їжа!",
            MealLine::ElfKibble => "!#?&* ельфійський корм!",
            MealLine::LittleGoesLongWay => "Навіть крихти вистачає надовго.",
            MealLine::SkipWork => "\"Гей-го, го-гум, мабуть, сьогодні я не піду на роботу.\"",
            MealLine::SinisterLaughter => "зловісний сміх, поки засинаєте...",
            MealLine::BodyTransparent(true) => "Ваше тіло набуває звичайної прозорості...",
            MealLine::BodyTransparent(false) => "Ваше тіло набуває дивної прозорості...",
            MealLine::JunkMail => "Ця рекламна пошта не надто поживна.",
            MealLine::Yuck(true) => "Фу!",
            MealLine::Yuck(false) => "Фу.",
            MealLine::Yum(true) => "Ням!",
            MealLine::Yum(false) => "Ням.",
            MealLine::NeedsSalt => "Бракує солі...",
            MealLine::ChewingGum(true) => "Четверо з п'яти стоматологів радять.",
            MealLine::ChewingGum(false) => "Чиста насолода від жування!",
            MealLine::YabbaDabba => "Ябба-дабба смакота!",
            MealLine::CookieScrap => "У цьому печиві клаптик паперу.",
            MealLine::PityCannotRead => "Як шкода, що ви не можете його прочитати!",
            MealLine::ItReads => "Там написано:",
            MealLine::UnsafeFromAcid => "Ви більше не почуваєтеся захищеними від кислоти.",
            MealLine::UnsafeFromStoning => "Ви більше не почуваєтеся захищеними від скам\'яніння.",
            _ => "",
        }
    }
}
