//! C polyself.c `dohide` and insight.c `youhiding`: a hider hides, a mimic
//! poses as a strange object.

use nethacked_arena::MApType;
use nethacked_data::mondata::{
    digests, hides_under, humanoid, is_clinger, is_hider, touch_petrifies,
};
use nethacked_data::{ItemKindId as K, ObjIdx};
use nethacked_i18n::grammar::an;
use nethacked_i18n::{CantHide, Hiding, Messages, PowerLine};
use nethacked_types::{Coord, Locale, Tile, TrapType};

use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};
use nethacked_data::Prop;

impl SimulationWorld {
    /// C `U_AP_TYPE`: what the hero poses as.
    pub(crate) fn u_ap_type(&self) -> MApType {
        self.arena.actors[self.player_id].mon.m_ap_type
    }

    /// C `is_obj_mappear(&gy.youmonst, otyp)`; `None` is `STRANGE_OBJECT`.
    // C: monst.h is_obj_mappear
    pub(crate) fn hero_poses_as(&self, kind: Option<K>) -> bool {
        let look = self.arena.actors[self.player_id].mon.mappearance;
        let otyp = kind.map_or(0, |k| u32::from(k.obj_index().c_otyp()));
        self.u_ap_type() == MApType::Object && look == otyp
    }

    /// `gy.youmonst.m_ap_type = M_AP_NOTHING`: she looks like herself.
    pub(crate) fn hero_stops_posing(&mut self) {
        let you = &mut self.arena.actors[self.player_id].mon;
        you.pose(MApType::Nothing, 0);
    }

    /// C `dohide()`; whether it takes time.
    // C: polyself.c dohide
    pub(super) fn dohide(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let Some(ptr) = self.youmonst_data().cloned() else {
            return false;
        };
        let ismimic = ptr.glyph == 'm'; // S_MIMIC
        let on_ceiling = is_clinger(&ptr) || self.flying();
        let here = self.hero_coord();
        let posing = ismimic && self.u_ap_type() != MApType::Nothing;
        // can't hide while being held (or holding) or while trapped (except
        // for floor hiders [trapper or mimic] in pits)
        if let Some(why) = self.cannot_hide(on_ceiling) {
            say(events, Messages::cant_hide(why, self.locale));
            if self.plight.uundetected || posing {
                self.plight.uundetected = false;
                self.hero_stops_posing();
            }
            return false;
        }
        // note: hero-as-eel handling is incomplete but unnecessary; such
        // critters aren't offered the option of hiding via #monster
        if ptr.glyph == ';' && !self.is_pool(here) {
            self.eel_on_land(here, events);
            return false;
        }
        if hides_under(&ptr) {
            if let Some(took) = self.nothing_good_to_hide_under(here, events) {
                self.plight.uundetected = false;
                return took;
            }
        }
        // Planes of Air and Water
        let floor_hider = is_hider(&ptr) && !self.flying();
        let nowhere = if on_ceiling && !self.has_ceiling() {
            Some(PowerLine::NowhereAbove)
        } else if floor_hider && (self.is_airlevel() || self.is_waterlevel()) {
            Some(PowerLine::NowhereBeneath)
        } else {
            None
        };
        if let Some(line) = nowhere {
            self.power_line(line, events);
            self.plight.uundetected = false;
            return false;
        }
        if self.plight.uundetected || posing {
            self.youhiding(true, events); // "you are already hiding"
            return false;
        }
        if ismimic {
            // should bring up a dialog "what would you like to imitate?"
            let you = &mut self.arena.actors[self.player_id].mon;
            you.pose(MApType::Object, 0); // STRANGE_OBJECT
        } else {
            self.plight.uundetected = true;
        }
        self.youhiding(false, events); // "you are now hiding"
        true
    }

    // C: part of polyself.c dohide
    fn cannot_hide(&self, on_ceiling: bool) -> Option<CantHide> {
        let Some(ustuck) = self.plight.ustuck else {
            let pit = self.plight.utraptype == UTrapType::Pit;
            let trapped = self.plight.utrap != 0 && (!pit || on_ceiling);
            return trapped.then_some(CantHide::Trapped);
        };
        let holder = self.mdat(ustuck);
        Some(if self.plight.uswallow {
            match holder.is_some_and(digests) {
                true => CantHide::Swallowed,
                false => CantHide::Engulfed,
            }
        } else if !self.youmonst_data().is_some_and(sticks) {
            CantHide::BeingHeld
        } else if holder.is_some_and(humanoid) {
            CantHide::HoldingSomeone
        } else {
            CantHide::HoldingCreature
        })
    }

    // not modelled: hliquid, a hallucinated liquid (M8)
    // C: part of polyself.c dohide
    fn eel_on_land(&mut self, here: Coord, events: &mut Vec<GameEvent>) {
        if matches!(self.level.get_tile(here), Tile::Fountain { .. }) {
            self.power_line(PowerLine::FountainNotDeep, events);
        } else {
            say(events, &Messages::no_water_to_hide_in("water", self.locale));
        }
        self.plight.uundetected = false;
    }

    /// Nothing lies here to hide under, or nothing but cockatrice corpses:
    /// whether the command that ends here takes time.
    // C: part of polyself.c dohide
    fn nothing_good_to_hide_under(
        &mut self,
        here: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<bool> {
        let pile = self.arena.items_at_floor(here);
        let Some(&otop) = pile.first() else {
            self.power_line(PowerLine::NothingToHideUnder, events);
            return Some(false);
        };
        let mut ct = 0;
        for otmp in pile {
            let item = &self.arena.items[otmp];
            let petrifies = self.otyp(otmp) == Some(K::CORPSE)
                && self.corpse_def(item).is_some_and(touch_petrifies);
            if !petrifies {
                return None;
            }
            ct += item.quantity;
        }
        if self.h_or_e(Prop::StoneRes) {
            return None;
        }
        // for the plural case, we'll say "cockatrice corpses" or "chickatrice
        // corpses" depending on the top of the pile even if both types are
        // present
        let name = self.cxname_observe(otop);
        let corpses = match (ct, self.locale) {
            (1, _) => an(&name),
            (_, Locale::En) => format!("{name}s"),
            (_, Locale::Uk) => name,
        };
        // no need to check poly_when_stoned(); no hide-underers can turn into
        // stone golems instead of becoming petrified
        say(events, &Messages::hiding_is_fatal(&corpses, self.locale));
        self.instapetrify(&format!("hiding under {corpses}"), events);
        Some(true) // only reach here if life-saved
    }

    /// C `youhiding(FALSE, already)`: "You are now hiding on the ceiling."
    // not modelled: `via_enlghtmt`, the line of the enlightenment (M8)
    // C: insight.c youhiding
    fn youhiding(&self, already: bool, events: &mut Vec<GameEvent>) {
        let how = self.how_hidden();
        say(
            events,
            &Messages::you_are_hiding(&how, already, self.locale),
        );
    }

    // C: part of insight.c youhiding
    fn how_hidden(&self) -> Hiding {
        let here = self.hero_coord();
        match self.u_ap_type() {
            MApType::Nothing => {}
            // mimic; hero is only able to mimic a strange object or gold or
            // hallucinatory alternative to gold
            MApType::Object => return Hiding::Mimicking(self.posed_typename()),
            MApType::Furniture => return Hiding::MimickingSomething,
            MApType::Monster => return Hiding::MimickingSomeone,
        }
        let ptr = self.youmonst_data().filter(|_| self.plight.uundetected);
        let Some(ptr) = ptr else {
            return Hiding::Plainly; // shouldn't happen
        };
        if ptr.glyph == ';' {
            match self.is_pool(here) {
                true => Hiding::InWater(self.waterbody_name(here)),
                false => Hiding::Plainly,
            }
        } else if hides_under(ptr) {
            match self.arena.items_at_floor(here).first() {
                Some(&o) => Hiding::Underneath(self.ansimpleoname(o)),
                None => Hiding::Plainly,
            }
        } else if is_clinger(ptr) || self.flying() {
            // Flying: 'lurker above' hides on ceiling but doesn't cling
            Hiding::OnCeiling(self.ceiling(here))
        } else if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::Pit {
            // on floor; is_hider() but otherwise not special: 'trapper'
            Hiding::InPit {
                spiked: self.trap_at(here) == Some(TrapType::SpikedPit),
            }
        } else {
            Hiding::OnSurface(self.surface(here))
        }
    }

    /// `simple_typename(gy.youmonst.mappearance)`.
    fn posed_typename(&self) -> String {
        let look = self.arena.actors[self.player_id].mon.mappearance;
        let idx = u16::try_from(look).ok().and_then(ObjIdx::from_c_otyp);
        match idx {
            Some(idx) => self.simple_typename(idx),
            None => nethacked_i18n::t_explain("strange object", self.locale),
        }
    }

    /// C `mimic_obj_name(&gy.youmonst)`: the object she poses as, to who
    /// takes her for it.
    // C: objnam.c mimic_obj_name
    pub(crate) fn hero_mimic_obj_name(&self) -> String {
        let gold = self.hero_poses_as(Some(K::GOLD_PIECE));
        if gold || self.u_ap_type() != MApType::Object || self.hero_poses_as(None) {
            return Messages::mimic_obj_word(gold, self.locale).to_string();
        }
        self.posed_typename()
    }
}
