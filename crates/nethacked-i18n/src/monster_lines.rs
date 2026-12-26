//! The lines of what monsters do (M5a and the attacks), one file per lane. The module list below is one line per
//! module, each with what it holds, so that two lanes that add a module merge without a conflict
//! (`.gitattributes`: `merge=union`); no prose here names the modules.

mod arrival; // what the hero is told when she comes to a level (M6b C3)
mod bill; // the shop bill and its prices (B1)
mod bridge; // the drawbridge and who stands there (M6c B1)
mod cast; // a monster's spells
mod chat; // the hero's running and travel, #chat and the level's sounds (R1, C1)
mod chest_trap; // a trapped box (M6a T4)
mod create; // a monster that comes into being
mod damage; // the elements, erosion and afflictions of attacks
mod death; // a monster that dies
mod dig; // digging (M6a D1)
mod dip; // dipping (M7a Q1)
mod dungeon; // the ground under the hero (M6b D1)
mod ending; // the guardian angel and the offering (M6c E1)
mod engrave; // engraving (M7a G1)
mod engulf; // engulfing, gazes and passive answers
mod fight; // monsters against monsters; what the hero finds when she attacks or searches
mod fix; // the findings carried to the attacks' last wave (Q1, Q2)
mod forms; // the hero's form on her way (M7c Y2)
mod fountain; // fountains (M6a F1)
mod gas; // gas clouds (M6a R1)
mod gear; // what monsters wear and wield
mod grab; // thieves
mod hit; // the helpers of the monsters' attacks
mod leash; // the leash and the whistles
mod left; // the lines the last card of the shops found missing (Q4)
mod level; // the words a new level is made with (L3)
mod listen; // the stethoscope and the tipped hat
mod lock; // locks and boxes: picking, forcing, doors (M6a L1)
mod lock_doors; // doors held shut or blocked (M6a L1)
mod marker; // writing with a marker (M7a G1)
mod meal; // what monsters pick up and eat
mod minion; // demons and minions
mod mirror; // the mirror (M7a W1)
mod misc; // a monster's other items and its cures
mod muse; // the items monsters use
mod music; // the hero's instruments (M6c U1)
mod overview; // the dungeon overview and the levels' names (M6b V1)
mod pets; // pets
mod pit; // pits, holes, webs, mines and boulders, and what holds the hero (M6a T2)
mod planes; // the Planes of Air, Fire and Water (M6c W1)
mod potion; // potions that hit, are breathed and dipped into (M7a Q1)
mod query; // the shop and town questions (H0)
mod ray; // the ray, the breath and explosions
mod reach; // the whip, the pole-weapons and the hook
mod rider; // what happens to a rider
mod ritual; // the invocation (M6c R1)
mod seduce; // a foocubus's seduction
mod shk; // the shopkeeper (S1)
mod sink; // sinks, and what she may drink from or dip into (M6a F1)
mod sit; // sitting, thrones and eggs (M6a F2)
mod speech; // a gremlin in the light, a freed prisoner (M7c Y3)
pub use speech::Wail;
mod status; // the one line about a monster or the hero
mod steed; // riding
mod tele; // teleports and changes of level (M6a E1)
mod temple; // the temple's priest and the vault's guard (T1, V1)
mod throw; // missiles, knockback and hurtling
mod trap; // traps and terrain, for every lane (M6a H0)
mod trapfx; // what a trap says when it goes off (M6a T1)
mod travel; // how monsters travel
mod turn; // a monster's turn
mod untrap; // #untrap (M6a T4)
mod untrap_help; // out of a pit, let go by magic (M6a T4)
mod water; // water, lava and ice (M6a W1)
mod wizard; // the Wizard of Yendor and those who curse the hero
mod zap; // the hero's wands and what they do (M7a W1)

pub use bill::pay::{Deal, NoGold, NotSold, Offer, PayLine, SoldInside, Takes};
pub use bill::{ForYou, Honorific, PriceFor, UsageFee};
pub use bridge::{BridgeFate, BridgeSound};
pub use cast::{CastLine, InsectsSeen, SpellAim};
pub use chat::{LevelSound, MonDoes, MonSays, VaultSound};
pub use chest_trap::{ChestLine, GasLook, LuckyTrap};
pub use create::Near;
pub use damage::{Element, Erosion, Holder, OnFire};
pub use death::{Burst, BurstSound, DoorSmash, GolemEnd, Growth};
pub(crate) use dig::dig_killer_uk;
pub use dig::{next_boulder, BarSound, BoulderPlug, GateStr, Muffled, PastBoulder};
pub use dig::{
    AdjPit, ChewDone, ChewTarget, DigDone, DigFail, DigTarget, Fumble, GraveFind, Swing,
};
pub use dip::{LessWorn, PotionDipLine};
pub use ending::{AngelVoice, SmokeColor, TooSoon};
pub use engrave::{EngraveLine, Script, WandWrites};
pub use engulf::{Blast, BreakTrail, EngulfLine, Engulfer, Felt, Inside, Kept};
pub use fight::{Futile, MimicLook};
pub(crate) use fix::named_killer_uk;
pub use fix::{ArmorDust, Bumped, Lapidify, RiderRise, SafeCmd};
pub(crate) use fountain::below_uk;
pub(crate) use fountain::fingers_uk;
pub use fountain::{DipLine, FountainLine};
pub use gear::{ArtiLight, MonGender, MonHand, Shines, Welded};
pub use hit::{GrabTarget, HiddenUnder, HitVerb, Lunge, MmVerb, Smile, SwingVerb, WildMiss};
pub use leash::{HeldByPet, LeashLine, LeashedTo, MagicSound, NoLeash, WhistleLine, Whistled};
pub use listen::{DeadJim, FoundOut, StatueHealth, SteSound, SteWords, TipLine};
pub use lock::{BoxVerb, Forcing, LockAct, LockWork, NoForce, NoLock, NoLonger};
pub use lock_doors::DoorHands;
pub use marker::{MarkerLine, Paper};
pub use meal::{Fading, MealGift, MealSound};
pub use minion::Environ;
pub use mirror::MirrorSelf;
pub use muse::{Escape, Healed, MuseSound};
pub use music::{PlayMode, Riff, ShakenPlace, Topples};
pub use overview::{AskName, BranchWay, DungeonSpan, EntranceAt, HereMark, LevelPlace};
pub use overview::{OverviewFeatures, OverviewNote, OverviewWay};
pub use pets::{AnimalNoise, Reflector, HALLU_SOUNDS};
pub use pit::{
    Awakes, Crash, DontFall, EdgeWay, FootUnder, HeldIn, MonFoot, PitFall, Rumbling, WebWay,
};
pub use potion::{CrashOn, DipGlow, PotionLine, PotionOnMon};
pub use ray::door::DoorLoss;
pub use ray::ZhituLine;
pub(crate) use reach::whip_killer_uk;
pub use reach::{HookEnd, LeaderLine, ReachLine, WhipBlow, WhipWrap, Yank};
pub(crate) use rider::riding_killer_uk;
pub use rider::{Plucks, RiderLine, SaddleGlow};
pub use seduce::{Endearment, NightLine, TakeOffWhy};
pub use sink::{BackUp, DipInto, DrinkFrom, SinkLine, Tap};
pub use sit::{SitLine, ThroneLine};
pub use status::{BodySize, StatusFigures, StatusNote};
pub use steed::{DismountLine, KickSteed, MountLine, SaddleLine};
pub use tele::{MonLeavesBy, SurfaceBy, TeleLack};
pub use temple::{GodRoar, GuardSays, PriestThanks, VaultLine};
pub use trap::{MonSelfTouch, SelfTouch, Squeeze};
pub use trapfx::burn::{Gush, Homesick, Lethargy};
pub use trapfx::BearMisses;
pub use turn::{DoorChange, Draft, Hearing, InLava, Locks, Sense, Stop};
pub(crate) use untrap::parts_uk;
pub use untrap::{CantUntrap, Disarmed, UntrapLine, WebCut};
pub use untrap_help::LetGoBy;
pub use water::{BoulderPlugs, FloorLine, LiquidLine, WaterPlace, ZapLine};
pub use wizard::Warmth;
pub use zap::{CasterLine, JumpLine, LegWork, ThrowLine};
pub use zap::{DoorMagic, Fleshier, LitField, Revealed, Shatters};
