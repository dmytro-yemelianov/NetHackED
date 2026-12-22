//! The lines of W1 that take no word: one enum per place, C's text beside the
//! Ukrainian one.

use nethacked_types::Locale;

/// What happens to things on the floor (C trap.c, do.c, apply.c).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloorLine {
    /// C `fire_damage` (trap.c:4499).
    ContentsFallOut,
    /// C `fire_damage_chain` (trap.c:4570).
    SmellSmoke,
    /// C `boulder_hits_pool` (do.c:116).
    NowCross,
    /// C `boulder_hits_pool` (do.c:151).
    SinksWithoutTrace,
    /// C `boulder_hits_pool` (do.c:139).
    DryLandAgain,
    /// C `flooreffects` (do.c:293).
    Splash,
    /// C `flooreffects` (do.c:295).
    Plop,
    /// C `melt_ice` (zap.c:5047).
    IceCracklesMelts,
    /// C `melt_ice_away` (zap.c:5131).
    IceMeltsAway,
    /// C `pickup_checks` (hack.c:3808).
    CannotDive,
    /// C `pickup_checks` (hack.c:3812).
    CannotSeeBottom,
    /// C `pickup_checks` (hack.c:3819).
    CannotReachBottom,
    /// C `pickup_checks` (hack.c:3822).
    WouldBurn,
}

impl FloorLine {
    const fn both(self) -> (&'static str, &'static str) {
        match self {
            Self::ContentsFallOut => ("Its contents fall out.", "Вміст висипається."),
            Self::SmellSmoke => ("You smell smoke.", "Ви чуєте запах диму."),
            Self::NowCross => ("Now you can cross it!", "Тепер можна перейти!"),
            Self::SinksWithoutTrace => ("It sinks without a trace!", "Він тоне без сліду!"),
            Self::DryLandAgain => ("You find yourself on dry land again!", "Ви знову на суші!"),
            Self::Splash => ("Splash!", "Плюх!"),
            Self::Plop => ("Plop!", "Бульк!"),
            Self::IceCracklesMelts => ("The ice crackles and melts.", "Лід тріщить і тане."),
            Self::IceMeltsAway => ("Some ice melts away.", "Частина льоду розтала."),
            Self::CannotDive => (
                "You cannot dive into the water to pick things up.",
                "Ви не можете пірнути у воду, щоб щось підняти.",
            ),
            Self::CannotSeeBottom => (
                "You can't even see the bottom, let alone pick up something.",
                "Ви навіть дна не бачите, не те що щось підняти.",
            ),
            Self::CannotReachBottom => (
                "You can't reach the bottom to pick things up.",
                "Ви не дістаєте до дна, щоб щось підняти.",
            ),
            Self::WouldBurn => (
                "You would burn to a crisp trying to pick things up.",
                "Ви згоріли б ущент, якби спробували щось підняти.",
            ),
        }
    }

    /// The line.
    pub const fn text(self, locale: Locale) -> &'static str {
        match locale {
            Locale::En => self.both().0,
            Locale::Uk => self.both().1,
        }
    }
}

/// What happens to the hero in water, in lava or on ice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiquidLine {
    /// C `drown` (trap.c:5083).
    SinkLikeRock,
    /// C `drown` (trap.c:5083).
    SinkLikeTitanic,
    /// C `drown` (trap.c:5091).
    YouRust,
    /// C `drown` (trap.c:5108).
    NotDrowning,
    /// C `drown` (trap.c:5113).
    TouchBottom,
    /// C `drown` (trap.c:5111).
    KeelHitsBottom,
    /// C `drown` (trap.c:5128).
    AttemptTeleport,
    /// C `drown` (trap.c:5134).
    TeleportFails,
    /// C `drown` (trap.c:5146).
    SuddenlyWake,
    /// C `drown` (trap.c:5159).
    TryCrawl,
    /// C `drown` (trap.c:5161).
    DumpGear,
    /// C `drown` (trap.c:5163).
    Pheew,
    /// C `drown` (trap.c:5168).
    InVain,
    /// C `drown` (trap.c:5171).
    Drown,
    /// C `drown` (trap.c:5191).
    StillDrowning,
    /// C `lava_effects` (trap.c:6876).
    LavaBurnsYou,
    /// C `lava_effects` (trap.c:6927).
    BurnToCrisp,
    /// C `lava_effects` (trap.c:6927).
    BoilAway,
    /// C `lava_effects` (trap.c:6933).
    StillBurning,
    /// C `sink_into_lava` (trap.c:7010).
    SinkAndDie,
    /// C `sink_into_lava` (trap.c:6985).
    SinkDeeper,
    /// C `pooleffects` (hack.c:3243).
    LeaveWater,
    /// C `pooleffects` (hack.c:3250).
    PopOut,
    /// C `pooleffects` (hack.c:3252).
    FlyOut,
    /// C `pooleffects` (hack.c:3254).
    RiseAbove,
    /// C `switch_terrain` (hack.c:3182).
    CannotLevitate,
    /// C `switch_terrain` (hack.c:3195).
    CannotFly,
    /// C `switch_terrain` (hack.c:3207).
    StartFlying,
    /// C `spoteffects` (hack.c:3405).
    IceSlushy,
    /// C `spoteffects` (hack.c:3406).
    IceShifts,
    /// C `spoteffects` (hack.c:3407).
    IceBreaks,
    /// C `handle_tip` (hack.c:1867).
    SwimTip,
    /// C `Amulet_off` (do_wear.c:1123).
    InhaleWater,
    /// C `Amulet_off` (do_wear.c:1131).
    PoisonGas,
    /// C `hurtle_step` (dothrow.c:815).
    CrashIntoBars,
    /// C `hurtle_step` (dothrow.c:931).
    OverMoat,
    /// C `hurtle_step` (dothrow.c:931).
    OverPool,
    /// C `hurtle_step` (dothrow.c:934).
    OverLava,
    /// C `float_down` (trap.c:4131).
    Crashed,
    /// C `float_down` (trap.c:4133).
    FallOver,
    /// C `dodown` (do.c:1207).
    OutOfHiding,
}

/// C's text and the Ukrainian one, in the order of [`LiquidLine`].
#[rustfmt::skip] // one line per text
const LIQUIDLINES: [(&str, &str); 41] = [
    ("You sink like a rock.", "Ви тонете, як камінь."),
    ("You sink like the Titanic.", "Ви тонете, як «Титанік»."),
    ("You rust!", "Ви іржавієте!"),
    ("But you aren't drowning.", "Але ви не тонете."),
    ("You touch bottom.", "Ви торкаєтеся дна."),
    ("Your keel hits the bottom.", "Ваш кіль ударяється об дно."),
    ("You attempt a teleport spell.", "Ви пробуєте закляття телепортації."),
    ("The attempted teleport spell fails.", "Закляття телепортації не вдається."),
    ("Suddenly you wake up!", "Раптом ви прокидаєтеся!"),
    ("You try to crawl out of the water.", "Ви намагаєтеся виповзти з води."),
    ("You dump some of your gear to lose weight...", "Ви викидаєте частину спорядження, щоб полегшати..."),
    ("Pheew!  That was close.", "Фух!  Ледь врятувалися."),
    ("But in vain.", "Але марно."),
    ("You drown.", "Ви тонете."),
    ("You're still drowning.", "Ви досі тонете."),
    ("The lava here burns you!", "Лава тут обпікає вас!"),
    ("You burn to a crisp...", "Ви згоряєте вщент..."),
    ("You boil away...", "Ви википаєте..."),
    ("You're still burning.", "Ви досі горите."),
    ("You sink below the surface and die.", "Ви занурюєтеся з головою й гинете."),
    ("You sink deeper into the lava.", "Ви глибше грузнете в лаві."),
    ("You leave the water...", "Ви покидаєте воду..."),
    ("You pop out of the water like a cork!", "Ви вискакуєте з води, як корок!"),
    ("You fly out of the water.", "Ви вилітаєте з води."),
    ("You slowly rise above the surface.", "Ви повільно піднімаєтеся над поверхнею."),
    ("You can't levitate in here.", "Тут ви не можете левітувати."),
    ("You can't fly in here.", "Тут ви не можете літати."),
    ("You start flying.", "Ви починаєте летіти."),
    ("The ice seems very soft and slushy.", "Лід здається дуже м'яким і талим."),
    ("You feel the ice shift beneath you!", "Ви відчуваєте, як лід рухається під вами!"),
    ("The ice, is gonna BREAK!", "Лід зараз ТРІСНЕ!"),
    ("(Tip: use 'm' prefix to step in if you really want to.)", "(Порада: префікс 'm' дає ступити туди, якщо ви справді хочете.)"),
    ("You suddenly inhale an unhealthy amount of water!", "Ви раптом вдихаєте нездорову кількість води!"),
    ("You are breathing poison gas!", "Ви дихаєте отруйним газом!"),
    ("You crash into some iron bars.  Ouch!", "Ви врізаєтеся в залізні ґрати.  Ой!"),
    ("You move over a moat.", "Ви пролітаєте над ровом."),
    ("You move over a pool.", "Ви пролітаєте над водоймою."),
    ("You move over some lava.", "Ви пролітаєте над лавою."),
    ("Bummer!  You've crashed.", "Облом!  Ви розбилися."),
    ("You fall over.", "Ви падаєте."),
    ("You fly out of hiding.", "Ви вилітаєте зі схованки."),
];

impl LiquidLine {
    const fn both(self) -> (&'static str, &'static str) {
        LIQUIDLINES[self as usize]
    }

    /// The line.
    pub const fn text(self, locale: Locale) -> &'static str {
        match locale {
            Locale::En => self.both().0,
            Locale::Uk => self.both().1,
        }
    }
}

/// What a ray does to the square (C zap.c `zap_over_floor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZapLine {
    /// C zap.c:5170.
    WebBurns,
    /// C zap.c:5179.
    HissingGas,
    /// C zap.c:5181.
    Uneventful,
    /// C zap.c:5198.
    SomeEvaporates,
    /// C zap.c:5206.
    Evaporates,
    /// C zap.c:5235.
    SteamBillows,
    /// C zap.c:5286.
    LavaSolidifies,
    /// C zap.c:5291.
    WaterFreezes,
    /// C zap.c:5306.
    ThroughRock,
    /// C zap.c:5310.
    StuckInRock,
}

impl ZapLine {
    const fn both(self) -> (&'static str, &'static str) {
        match self {
            Self::WebBurns => ("A web bursts into flames!", "Павутиння спалахує!"),
            Self::HissingGas => ("You hear hissing gas.", "Ви чуєте шипіння пари."),
            Self::Uneventful => (
                "That seemed remarkably uneventful.",
                "Здається, нічого особливого не сталося.",
            ),
            Self::SomeEvaporates => ("Some water evaporates.", "Частина води випаровується."),
            Self::Evaporates => ("The water evaporates.", "Вода випаровується."),
            Self::SteamBillows => (
                "Steam billows from the fountain.",
                "Із фонтана клубочиться пара.",
            ),
            Self::LavaSolidifies => ("The lava cools and solidifies.", "Лава холоне й твердне."),
            Self::WaterFreezes => ("The water freezes.", "Вода замерзає."),
            Self::ThroughRock => (
                "You pass through the now-solid rock.",
                "Ви проходите крізь камінь, що затвердів.",
            ),
            Self::StuckInRock => (
                "You are firmly stuck in the cooling rock.",
                "Ви міцно застрягли в камені, що холоне.",
            ),
        }
    }

    /// The line.
    pub const fn text(self, locale: Locale) -> &'static str {
        match locale {
            Locale::En => self.both().0,
            Locale::Uk => self.both().1,
        }
    }
}
