//! How an artifact warns the hero: the glow of the elven blades and the heat
//! of the Master Key (C artifact.c), and the count of the monsters in view that
//! drives the first (C display.c `see_monsters`).

use nethacked_arena::ItemId;
use nethacked_data::{Prop, WornMask};
use nethacked_i18n::objnam::Shine;
use nethacked_i18n::{Glowing, Messages};
use nethacked_types::{Coord, Tile};

use crate::events::GameEvent;
use crate::uhitm::Shown;
use crate::world::{say, SimulationWorld};

/// C `glow_strength(count)`: how strongly it glows, 0 to 3.
// C: artifact.c glow_strength
fn glow_strength(count: i32) -> usize {
    match count {
        13.. => 3,
        5.. => 2,
        1.. => 1,
        _ => 0,
    }
}

impl SimulationWorld {
    /// C `see_monsters()`: the monsters in view have been seen, and those an
    /// artifact warns of are counted. The frontends draw the map.
    // C: display.c see_monsters
    pub(crate) fn see_monsters(&mut self, events: &mut Vec<GameEvent>) {
        // steed and unseen engulfer/holder/holdee are recognized via touch
        // even if they aren't going to be rendered
        for m in [self.usteed(), self.plight.ustuck].into_iter().flatten() {
            if let Some(m) = self.arena.actors.get_mut(m) {
                m.mon.meverseen = true;
            }
        }
        self.newsym_monsters_in_view();
        let count = self.warned_of_by_artifact();
        // make Sting glow blue or stop glowing if required
        if count != self.moveloop.glow.warn_obj_cnt {
            self.Sting_effects(count, events);
            self.moveloop.glow.warn_obj_cnt = count;
        }
    }

    /// The monsters on the level of the kinds an artifact warns of.
    // C: part of `see_monsters` (display.c)
    fn warned_of_by_artifact(&self) -> i32 {
        let kinds = self.moveloop.glow.warntype_obj;
        if kinds == 0 || !self.h_or_e(Prop::WarnOfMon) {
            return 0;
        }
        let of_kind = |m| self.mdat(m).is_some_and(|d| d.flags2 & kinds as u32 != 0);
        self.fmon().into_iter().filter(|m| of_kind(*m)).count() as i32
    }

    /// C `Sting_effects(orc_count)`: the glow of Sting, Orcrist and Grimtooth
    /// as the count of what they warn of changes to `orc_count`; -1 tells that
    /// blindness has just been toggled.
    // C: artifact.c Sting_effects
    #[allow(non_snake_case)] // C's name
    pub(crate) fn Sting_effects(&mut self, orc_count: i32, events: &mut Vec<GameEvent>) {
        let glows = ["ART_STING", "ART_ORCRIST", "ART_GRIMTOOTH"];
        let Some(uwep) = self
            .uwep()
            .filter(|_| glows.iter().any(|a| self.u_wield_art(a)))
        else {
            return;
        };
        let was = self.moveloop.glow.warn_obj_cnt;
        let (oldstr, newstr) = (glow_strength(was), glow_strength(orc_count));
        // 0 means blind rather than no applicable creatures
        let ongoing = if self.blind() { 0 } else { oldstr };
        let glow = if orc_count == -1 && was > 0 {
            // give a 'continue' message that eventual 'stop' message will match
            Glowing::Is(ongoing)
        } else if newstr > 0 && newstr != oldstr {
            // "you materialize on a different level" comes before it
            self.maybe_lvltport_feedback(events);
            match self.blind() {
                false => Glowing::Starts(newstr, newstr > oldstr),
                true if oldstr == 0 => Glowing::Quivers,
                true => return,
            }
        } else if orc_count == 0 && was > 0 {
            Glowing::Stops(ongoing)
        } else {
            return;
        };
        let name = self.bare_artifactname_observe(uwep);
        let color = self.glow_color(uwep);
        say(
            events,
            &Messages::artifact_glows(&name, glow, &color, self.locale),
        );
    }

    /// C `glow_color(arti_indx)`'s colour of the object's artifact.
    // not modelled: hcolor's random color of a hallucination (display RNG, M8)
    // C: artifact.c glow_color
    pub(crate) fn glow_color(&self, obj: ItemId) -> String {
        let art = self.get_artifact(obj);
        art.and_then(|a| self.ruleset.artifacts[a].powers.color.clone())
            .unwrap_or_default()
    }

    /// How `obj` shines as `doname` tells it: her wielded blade that warns
    /// of what is near, or an artifact light. A blind hero sees neither.
    // C: part of `doname_base` (objnam.c)
    pub(crate) fn shine_of(&self, obj: ItemId) -> Option<Shine> {
        if self.blind() {
            return None;
        }
        let count = self.moveloop.glow.warn_obj_cnt;
        let warned = self.uprop(Prop::WarnOfMon).extrinsic & WornMask::W_WEP.bits() != 0;
        if count != 0 && self.uwep() == Some(obj) && warned {
            return Some(Shine::Warns(glow_strength(count), self.glow_color(obj)));
        }
        let lit = self.arena.items[obj].obj.lamplit && self.artifact_light(obj);
        lit.then(|| Shine::Lit(self.arti_light_description(obj)))
    }

    /// C `count_surround_traps(x, y)`: the squares next to `at`, and it, with
    /// a trap that is not shown.
    // C: artifact.c count_surround_traps
    fn count_surround_traps(&self, at: Coord) -> i32 {
        let mut near = at.neighbors();
        near.push(at);
        let hidden = |c: Coord| {
            // the hero should be expecting a trap that is shown here
            let shown = self.seen_trap_sym(c).map(Shown::Cmap);
            if shown.is_some_and(|s| s == self.glyph_at(c)) {
                return false;
            }
            let trapped_box = |o| {
                self.otyp(o).is_some_and(crate::identify::is_container)
                    && self.arena.items[o].trapped
            };
            self.level.traps.contains_key(&c)
                || matches!(self.level.get_tile(c), Tile::Door { trapped: true, .. })
                || self.arena.items_at_floor(c).into_iter().any(trapped_box)
        };
        near.into_iter().filter(|&c| hidden(c)).count() as i32
    }

    /// Whether each turn shows the monsters again: she hallucinates, wears a
    /// helm of telepathy or is warned.
    // C: allmain.c moveloop_core
    pub(crate) fn redoes_monsters(&self) -> bool {
        self.hallucination()
            || self.unblind_telepat()
            || self.warning()
            || self.h_or_e(Prop::WarnOfMon)
    }

    /// C `mkot_trap_warn()`: the Master Key in her bare hand feels the traps
    /// next to her.
    // C: artifact.c mkot_trap_warn
    pub(crate) fn mkot_trap_warn(&mut self, events: &mut Vec<GameEvent>) {
        let mut ntraps = 0;
        if self.worn.uarmg.is_none() && self.u_wield_art("ART_MASTER_KEY_OF_THIEVERY") {
            ntraps = self.count_surround_traps(self.hero_coord());
            if ntraps != self.moveloop.glow.mkot_trap_warn_count {
                say(events, &Messages::key_feels(ntraps, self.locale));
            }
        }
        self.moveloop.glow.mkot_trap_warn_count = ntraps;
    }
}
