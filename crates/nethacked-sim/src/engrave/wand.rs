//! What each wand does when she engraves with it (engrave.c
//! `doengrave_sfx_item_WAN`), and its charge (zap.c `zappable`).

use nethacked_arena::ItemId;
use nethacked_core::artifacts_wands::{wand_charge_attempt, WandChargeAttempt};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{Messages, WandWrites};
use nethacked_types::Tile;

use super::{Doengrave, BURN, ENGRAVE, HEADSTONE};
use crate::actions::wand::WAND_WREST_CHANCE;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `blind_writing`: the writers of `blengr`, as `xcrypt` reads them.
// C: engrave.c blengr
const BLIND_WRITING: [&str; 9] = [
    "Ediard Asadov",
    "Pedro Bucaneg",
    "Howard Hille Johnson",
    "John Milton",
    "Petronella Moens",
    "Maria Josefa Mujia",
    "Melchiorre Murenu",
    "Edith Ranum",
    "Edward Rushton",
];

/// Lightning as she sees, hears or feels it.
// C: part of `doengrave_sfx_item_WAN` (engrave.c)
fn lightning(seen: bool, deaf: bool) -> WandWrites {
    match (seen, deaf) {
        (true, _) => WandWrites::Lightning,
        (false, false) => WandWrites::CracklingHeard,
        (false, true) => WandWrites::HairStandsUp,
    }
}

/// What a wand does to the surface alone, for those who see it.
// C: part of `doengrave_sfx_item_WAN` (engrave.c)
fn seen_on_the_surface(otyp: K) -> Option<WandWrites> {
    match otyp {
        K::WAN_SLOW_MONSTER => Some(WandWrites::BugsSlowDown),
        K::WAN_SPEED_MONSTER => Some(WandWrites::BugsSpeedUp),
        K::WAN_MAGIC_MISSILE => Some(WandWrites::BulletHoles),
        // can't tell sleep from death - Eric Backus
        K::WAN_SLEEP | K::WAN_DEATH => Some(WandWrites::BugsStop),
        _ => None,
    }
}

impl SimulationWorld {
    /// C `zappable(wand)`: whether `wand` has a charge, or gives up a last
    /// one; it is spent.
    // C: zap.c zappable
    pub(super) fn zappable(&mut self, wand: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let spe = self.spe(wand);
        let wrest = (spe == 0).then(|| self.rn2(WAND_WREST_CHANCE));
        match wand_charge_attempt(spe as i8, wrest) {
            Ok(WandChargeAttempt::Ready { spe, wrested }) => {
                if wrested {
                    say(events, Messages::wrest_last_charge(self.locale));
                }
                self.set_spe(wand, spe.into());
                true
            }
            _ => false,
        }
    }

    /// C `blengr()`.
    // C: engrave.c blengr
    fn blengr(&mut self) -> &'static str {
        BLIND_WRITING[self.rn2(BLIND_WRITING.len() as u32) as usize]
    }

    /// C `doengrave_sfx_item_WAN(de)`.
    // C: engrave.c doengrave_sfx_item_WAN
    pub(super) fn doengrave_sfx_item_wan(
        &mut self,
        de: &mut Doengrave,
        otmp: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        let seen = !self.blind();
        let erasable = de.oep.is_some_and(|old| old != HEADSTONE);
        match self.otyp(otmp) {
            // NODIR wands
            Some(
                K::WAN_LIGHT
                | K::WAN_SECRET_DOOR_DETECTION
                | K::WAN_STASIS
                | K::WAN_CREATE_MONSTER
                | K::WAN_WISHING
                | K::WAN_ENLIGHTENMENT,
            ) => self.zapnodir(otmp, events),
            // IMMEDIATE wands affect the previous engraving even if turning
            // to dust
            Some(K::WAN_STRIKING) => de.post_engr_text = Some(WandWrites::FightsYou),
            Some(K::WAN_POLYMORPH) => self.polymorph_engraving(de),
            // RAY wands
            Some(K::WAN_COLD) => {
                de.post_engr_text = seen.then_some(WandWrites::IceCubes);
                if de.oep == Some(BURN) {
                    self.engraving_vanishes(de, events);
                    de.dengr = true;
                }
            }
            Some(K::WAN_CANCELLATION | K::WAN_MAKE_INVISIBLE) if erasable => {
                self.engraving_vanishes(de, events);
                de.dengr = true;
            }
            Some(K::WAN_TELEPORTATION) if erasable => {
                self.engraving_vanishes(de, events);
                de.teleengr = true;
            }
            Some(K::WAN_DIGGING) => {
                de.kind = ENGRAVE;
                self.wand_shows_itself(de, otmp, "digging", events);
                de.post_engr_text = Some(self.drilling(de));
            }
            Some(K::WAN_FIRE) => {
                de.kind = BURN;
                self.wand_shows_itself(de, otmp, "fire", events);
                de.post_engr_text =
                    Some([WandWrites::HeatsUp, WandWrites::Flames][usize::from(seen)]);
            }
            Some(K::WAN_LIGHTNING) => {
                de.kind = BURN;
                self.wand_shows_itself(de, otmp, "lightning", events);
                de.doblind = seen;
                de.post_engr_text = Some(lightning(seen, self.deaf()));
            }
            Some(otyp) if seen => de.post_engr_text = seen_on_the_surface(otyp),
            _ => {}
        }
    }

    /// The text turns to another; a blind writer cannot tell, for it stays of
    /// the kind it was.
    // C: part of `doengrave_sfx_item_WAN` (engrave.c)
    fn polymorph_engraving(&mut self, de: &mut Doengrave) {
        let Some(old) = de.oep else {
            return;
        };
        if self.blind() {
            de.kind = old;
            de.buf = Some((self.blengr().into(), String::new()));
        } else {
            de.kind = 0; // random
            let (text, pristine) = self.random_engraving();
            de.buf = Some((text, pristine.into()));
        }
        de.dengr = true;
    }

    fn engraving_vanishes(&self, de: &Doengrave, events: &mut Vec<GameEvent>) {
        if !self.blind() {
            let surface = self.surface(de.at);
            say(events, &Messages::engraving_vanishes(surface, self.locale));
        }
    }

    /// "This maple wand is a wand of fire!", if she did not know.
    // C: part of `doengrave_sfx_item_WAN` (engrave.c)
    fn wand_shows_itself(
        &mut self,
        de: &mut Doengrave,
        otmp: ItemId,
        kind: &str,
        events: &mut Vec<GameEvent>,
    ) {
        if self.otyp(otmp).is_some_and(|k| !self.oc_name_known(k)) {
            let name = self.xname_observe(otmp);
            say(events, &Messages::this_wand_is(&name, kind, self.locale));
            de.doknown = true;
        }
    }

    /// What a wand of digging does to what she writes on.
    // C: part of `doengrave_sfx_item_WAN` (engrave.c)
    fn drilling(&self, de: &Doengrave) -> WandWrites {
        match self.level.get_tile(de.at) {
            _ if self.blind() && !self.deaf() => WandWrites::DrillingHeard,
            _ if self.blind() => WandWrites::TremorsFelt,
            Tile::Grave { .. } => WandWrites::ChipsOfHeadstone,
            _ if de.frosted => WandWrites::ChipsOfIce,
            Tile::Drawbridge { open: true, .. } => WandWrites::SplintersOfBridge,
            _ => WandWrites::Gravel,
        }
    }
}
