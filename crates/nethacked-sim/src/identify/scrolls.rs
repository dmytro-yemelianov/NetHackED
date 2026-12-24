//! What the scrolls of light, magic mapping, punishment, stinking cloud and
//! mail do (read.c). They are used up after their effect, as in C.

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Coord, ItemClass, Tile, COLNO, ROWNO};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::props::effects::dist2;
use crate::question::{MagicAsk, QuestionRow};
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// C `browse_map`'s `ter_typ` (flag.h:291).
const TER_MAP: u32 = 0x01;
const TER_TRP: u32 = 0x02;
const TER_OBJ: u32 = 0x04;
const TER_DETECT: u32 = 0x20;

/// Every square of the map, column by column as C's loops go.
fn whole_map() -> impl Iterator<Item = Coord> {
    (1..COLNO).flat_map(|x| (0..ROWNO).map(move |y| Coord::new_unchecked(x, y)))
}

impl SimulationWorld {
    /// Whether the scroll is still in the pack while it works: the others the
    /// engine uses up first.
    pub(crate) fn scroll_goes_last(kind: Option<K>) -> bool {
        matches!(
            kind,
            Some(
                K::SCR_LIGHT
                    | K::SCR_EARTH
                    | K::SCR_PUNISHMENT
                    | K::SCR_STINKING_CLOUD
                    | K::SCR_MAGIC_MAPPING
                    | K::SCR_MAIL
            )
        )
    }

    /// `seffects` of the scrolls that go last. C's `gk.known`.
    // C: part of read.c seffects
    pub(crate) fn seffects_last(
        &mut self,
        id: ItemId,
        sobj: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let kind = self.kind_of(sobj);
        if !Self::scroll_goes_last(kind) {
            return false;
        }
        if kind != Some(K::SCR_MAIL) {
            self.exercise(Attr::Wis, true, events); // just for trying
        }
        match kind {
            Some(K::SCR_LIGHT) => self.seffect_light(id, events),
            Some(K::SCR_EARTH) => self.seffect_earth(sobj, events),
            Some(K::SCR_PUNISHMENT) => self.seffect_punishment(id, events),
            Some(K::SCR_STINKING_CLOUD) => self.seffect_stinking_cloud(id, events),
            Some(K::SCR_MAGIC_MAPPING) => self.seffect_magic_mapping(sobj, events),
            _ => self.seffect_mail(sobj, events),
        }
    }

    /// The end of `doread` for a scroll that worked while in the pack.
    // C: part of read.c doread
    pub(crate) fn useup_read(&mut self, id: ItemId) {
        let last = self.arena.items.get(id).map(|item| self.kind_of(item));
        if last.is_some_and(Self::scroll_goes_last) {
            self.useup(id);
        }
    }

    /// `seffect_light`: the room is lit, or darkened by a cursed scroll; a
    /// confused hero gets lights round her, tame and harmless.
    // C: read.c seffect_light
    pub(crate) fn seffect_light(&mut self, sobj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let buc = self.arena.items[sobj].buc;
        if self.confusion() {
            return self.confused_light(buc, events);
        }
        let mut known = !self.blind();
        let cursed = buc == Buc::Cursed;
        self.litroom(!cursed, Some(sobj), events);
        if !cursed && self.lightdamage(sobj, true, 5, events) != 0 {
            known = true;
        }
        known
    }

    // C: part of read.c seffect_light
    fn confused_light(&mut self, buc: Buc, events: &mut Vec<GameEvent>) -> bool {
        let pm = match buc {
            Buc::Cursed => M::BLACK_LIGHT,
            _ => M::YELLOW_LIGHT,
        };
        let Some(pm) = self.species_index(pm).filter(|m| !self.is_gone(*m)) else {
            say(events, Messages::tiny_lights_sparkle(self.locale));
            return false;
        };
        // surround with cancelled tame lights which won't explode
        let mut sawlights = false;
        let numlights = self.rn1(2, 3) + 2 * i32::from(buc == Buc::Blessed);
        let flags = MmFlags::EDOG | MmFlags::NO_MINVENT | MmFlags::NOMSG;
        for _ in 0..numlights {
            let Some(mon) = self.makemon(Some(pm), Some(self.hero_coord()), flags, events) else {
                continue;
            };
            self.initedog(mon, true);
            let light = &mut self.arena.actors[mon];
            light.mon.msleeping = false;
            light.is_cancelled = true;
            sawlights |= self.canspotmon(&self.arena.actors[mon]);
        }
        if sawlights {
            say(events, Messages::lights_all_around(self.locale));
        }
        sawlights
    }

    /// `seffect_punishment`: a ball and chain, but guilt alone from a blessed
    /// scroll or a confused reading.
    // C: read.c seffect_punishment
    pub(crate) fn seffect_punishment(&mut self, sobj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if self.confusion() || self.arena.items[sobj].buc == Buc::Blessed {
            let feel = self.you_feel();
            say(events, &Messages::feel_guilty(feel, self.locale));
        } else {
            self.punish(Some(sobj), events);
        }
        true
    }

    /// `seffect_stinking_cloud`: she says where; the answer goes on in
    /// [`Self::stinking_cloud_at`].
    // C: read.c seffect_stinking_cloud
    pub(crate) fn seffect_stinking_cloud(
        &mut self,
        sobj: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let already_known = self.oc_name_known(K::SCR_STINKING_CLOUD);
        if !already_known {
            say(events, Messages::found_stinking_cloud(self.locale));
        }
        self.do_stinking_cloud(sobj, already_known);
        true
    }

    /// C `do_stinking_cloud(sobj, mention_stinking)` up to `getpos`. The
    /// question's one row is the scroll, which stays in the pack until then.
    // not modelled: getpos_sethilite of display_stinking_cloud_positions, the
    // squares the interface marks (M8)
    // C: read.c do_stinking_cloud
    fn do_stinking_cloud(&mut self, sobj: ItemId, mention_stinking: bool) {
        let prompt = Messages::cloud_where(mention_stinking, self.locale);
        let row = QuestionRow {
            item: sobj,
            letter: self.inv_letter(sobj),
            text: String::new(),
        };
        let ask = MagicAsk::CloudWhere { mention_stinking };
        self.ask_magic(ask, prompt.into(), vec![row]);
    }

    /// `do_stinking_cloud` with the square she gave, `None` if she gave none;
    /// then the end of `doread`.
    // C: part of read.c do_stinking_cloud
    pub(crate) fn stinking_cloud_at(
        &mut self,
        sobj: ItemId,
        cc: Option<Coord>,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(scroll) = self.arena.items.get(sobj).cloned() else {
            return;
        };
        match cc {
            None => say(events, Messages::never_mind(self.locale)),
            Some(cc) if !self.can_center_cloud(cc) => {
                let halluc = self.hallucination();
                let is_scroll = scroll.class == ItemClass::Scroll;
                let line = Messages::rotten_eggs(halluc, is_scroll, self.locale);
                say(events, line);
            }
            Some(cc) => {
                let sign = self.bcsign(sobj);
                self.create_gas_cloud(cc, 15 + 10 * sign, 8 + 4 * sign, events);
            }
        }
        self.learnscroll(&scroll);
        self.useup_read(sobj);
    }

    /// C `can_center_cloud(x, y)`.
    // C: read.c can_center_cloud
    fn can_center_cloud(&self, c: Coord) -> bool {
        self.valid_cloud_pos(c) && self.cansee(c) && dist2(c, self.hero_coord()) < 32
    }

    /// `seffect_magic_mapping` of a scroll or of the spell's book: the map of
    /// the level, blurred by a cursed scroll or by confusion.
    // not modelled: notice_mon_off and notice_mon_on, the option is never on (M8)
    // C: read.c seffect_magic_mapping
    pub(crate) fn seffect_magic_mapping(
        &mut self,
        sobj: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let loc = self.locale;
        let is_scroll = sobj.class == ItemClass::Scroll;
        if self.level.flags.nommap {
            let head = self.body_part(self.player_id, Part::Head);
            if !is_scroll {
                say(events, &Messages::map_spell_blocked(head, loc));
            } else {
                say(events, Messages::crazy_lines(loc));
                let halluc = self.hallucination();
                say(events, &Messages::modern_art(halluc, head, loc));
            }
            let long = self.hero.afflictions.transient.confused + self.rnd(30);
            self.make_confused(long, false, events);
            return false;
        }
        if is_scroll && sobj.buc == Buc::Blessed {
            // do_mapping() already reveals secret passages
            self.reveal_secret_doors();
        }
        say(events, Messages::map_coalesces(loc));
        let cval = sobj.buc == Buc::Cursed && !self.confusion();
        if cval {
            self.hero.afflictions.transient.confused = 1; // to screw up map
        }
        self.do_mapping(events);
        if cval {
            self.hero.afflictions.transient.confused = 0; // restore
            say(events, Messages::cannot_grasp_details(loc));
        }
        is_scroll
    }

    // C: part of read.c seffect_magic_mapping
    fn reveal_secret_doors(&mut self) {
        for at in whole_map() {
            if matches!(self.level.get_tile(at), Tile::SecretDoor { .. }) {
                self.cvt_sdoor_to_door(at);
                if self.is_rogue_level() {
                    self.unblock_point(at);
                }
            }
        }
    }

    /// `seffect_mail`: `spe` 2 is a scroll written with a marker, 1 one from
    /// the bones or a wish.
    // not modelled: readmail, the player's own mail (M8)
    // C: read.c seffect_mail
    pub(crate) fn seffect_mail(&self, sobj: &ItemRecord, events: &mut Vec<GameEvent>) -> bool {
        let odd = sobj.obj.o_id % 2 == 1;
        let line = match sobj.enchantment {
            2 => Messages::stamped_scroll(odd, self.locale),
            1 => Messages::junk_mail(odd, self.locale),
            _ => Messages::was_a_scroll_of_mail(self.locale),
        };
        say(events, line);
        true
    }

    /// C `do_mapping()`: the hero learns the ground of the whole level.
    // C: detect.c do_mapping
    pub(crate) fn do_mapping(&mut self, events: &mut Vec<GameEvent>) {
        let unconstrained = self.unconstrain_map(events);
        for at in whole_map() {
            let cnf = self.confusion();
            self.show_map_spot(at, cnf, events);
        }
        if !self.level.flags.hero_memory || unconstrained {
            let what = Messages::anything_of_interest(self.locale);
            self.browse_map(TER_DETECT | TER_MAP | TER_TRP | TER_OBJ, what, events);
            self.map_redisplay(events);
        } else {
            self.reconstrain_map(events);
        }
        self.exercise(Attr::Wis, true, events);
    }

    /// C `map_redisplay()`.
    // not modelled: docrt, under_water and under_ground, the map is drawn
    // every step (M8)
    // C: detect.c map_redisplay
    pub(crate) fn map_redisplay(&mut self, events: &mut Vec<GameEvent>) {
        self.reconstrain_map(events);
    }
}
