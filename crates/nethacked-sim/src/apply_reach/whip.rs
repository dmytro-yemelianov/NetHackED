//! The hero applies a bullwhip (C apply.c `use_whip`).

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_data::mondata::bigmonst;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, RoleId};
use nethacked_i18n::objnam::{singular, xname};
use nethacked_i18n::{makeplural, Messages, WhipBlow, WhipWrap, Yank};
use nethacked_types::{Coord, Locale, Tile};

use crate::end::Killer;
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::mturn::swap::tame;
use crate::pickup::Pickup;
use crate::question::Aim;
use crate::sight::UTrapType;
use crate::trap::parts::{mbodypart, Part};
use crate::world::maybe_half_phys;
use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// C `use_whip(obj)`: she wields it first, then is asked which way.
    // C: apply.c use_whip
    pub(crate) fn use_whip(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if self.uwep() != Some(obj) {
            if !self.wield_tool(obj, Some("lash"), events) {
                return false;
            }
            self.moveloop.canned_rub = Some(obj); // C cmdq: apply it again
            return true;
        }
        let prompt = Messages::in_what_direction(self.locale).to_string();
        self.ask_direction(prompt, obj, Aim::Whip);
        false
    }

    fn whip_says(&self, blow: WhipBlow, events: &mut Vec<GameEvent>) {
        say(events, Messages::whip_blow(blow, self.locale));
    }

    /// C `use_whip` once she has said which way.
    // C: apply.c use_whip
    pub(crate) fn use_whip_aimed(
        &mut self,
        obj: Option<ItemId>,
        dir: Option<(i32, i32, i32)>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let (Some(obj), Some((mut dx, mut dy, dz))) = (obj, dir) else {
            return false;
        };
        let u = self.hero_coord();
        if self.plight.uswallow {
            self.whip_says(WhipBlow::NoRoom, events);
            return true;
        }
        if self.hero_moves_at_random() {
            let (x, y) = self.confdir().delta();
            (dx, dy) = (x as i32, y as i32);
            self.plight.set_udir(dx, dy, dz);
        }
        let Some(at) = isok(u.x as i32 + dx, u.y as i32 + dy) else {
            self.whip_says(WhipBlow::Miss, events);
            return false;
        };
        let wall = matches!(self.level.get_tile(at), Tile::Water | Tile::LavaWall);
        if self.plight.uinwater {
            self.whip_says(WhipBlow::Resistance, events);
        } else if dz < 0 {
            let line = Messages::whip_flicks_a_bug(self.ceiling(u), self.locale);
            say(events, &line);
        } else if dz == 0 && wall {
            self.whip_splashes(obj, at, events);
        } else if dz > 0 || (dx, dy) == (0, 0) {
            self.whip_down(obj, wall, events);
        } else {
            self.whip_out(obj, at, events);
        }
        true
    }

    /// Some proficiency with a whip, 0 to 3.
    // C: part of apply.c use_whip
    fn whip_proficiency(&self) -> i32 {
        let dex = self.acurr(Attr::Dex);
        let mut proficient = i32::from(self.role_is(RoleId::Archaeologist));
        if dex < 6 {
            proficient -= 1;
        } else if dex >= 14 {
            proficient += dex - 14;
        }
        if self.whip_fumbles() {
            proficient -= 1;
        }
        proficient.clamp(0, 3)
    }

    /// C `Fumbling`.
    fn whip_fumbles(&self) -> bool {
        let fumbling = self.uprop(Prop::Fumbling);
        fumbling.intrinsic != 0 || fumbling.extrinsic != 0
    }

    /// The whip hits the water or, which burns it, the lava at `at`.
    // C: part of apply.c use_whip
    fn whip_splashes(&mut self, whip: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        self.whip_says(WhipBlow::Splash, events);
        if matches!(self.level.get_tile(at), Tile::Lava | Tile::LavaWall) {
            self.fire_damage(whip, false, at, events);
        }
    }

    /// The whip aimed at herself or down: her steed, the water, what lies
    /// there, else her own foot.
    // C: part of apply.c use_whip
    fn whip_down(&mut self, obj: ItemId, wall: bool, events: &mut Vec<GameEvent>) {
        let u = self.hero_coord();
        let proficient = self.whip_proficiency();
        let steed = self.usteed();
        if let Some(steed) = steed {
            // Sometimes you hit your steed by mistake
            if self.rn2(proficient as u32 + 2) == 0 {
                let line = Messages::you_whip(&self.monster_view(steed), self.locale);
                say(events, &line);
                return self.kick_steed(events);
            }
        }
        if wall || self.is_pool_or_lava(u) {
            return self.whip_splashes(obj, u, events);
        }
        if (self.levitation() || steed.is_some() || self.flying())
            && self.whip_snares(proficient, events)
        {
            return;
        }
        let spe = i32::from(self.arena.items[obj].enchantment);
        let dam = self.rnd(2) as i32 + self.hero_strength_damage_bonus() + spe;
        let foot = self.body_part(self.player_id, Part::Foot);
        say(events, &Messages::whip_hits_your_foot(foot, self.locale));
        let (him, his) = (self.uhim(), self.uhis());
        let killer = Killer::bare(format!("killed {him}self with {his} bullwhip"));
        let dam = maybe_half_phys(dam.max(1), self.half_physical_damage());
        self.losehp(dam, killer, events);
    }

    /// Have a shot at snaring something on the floor. A flyer can reach the
    /// floor so could just pick an item up, but allow snagging by whip too.
    // C: part of apply.c use_whip
    fn whip_snares(&mut self, proficient: i32, events: &mut Vec<GameEvent>) -> bool {
        let u = self.hero_coord();
        let Some(&otmp) = self.arena.items_at_floor(u).first() else {
            return false;
        };
        let of = self.corpsenm(otmp).map(|m| M(m as u16));
        let horse = matches!(of, Some(M::PONY | M::HORSE | M::WARHORSE));
        if horse && self.otyp(otmp) == Some(K::CORPSE) {
            self.whip_says(WhipBlow::DeadHorse, events);
            return true;
        }
        if proficient == 0 {
            return false;
        }
        self.observe_for_name(otmp);
        let name = singular(&self.obj_view(otmp), &xname, self.locale);
        let around = WhipWrap::OnFloor(&name, self.surface(u));
        say(events, &Messages::you_wrap_your_whip(around, self.locale));
        if self.rnl(6) != 0 || !matches!(self.pickup_object(otmp, 1, true, events), Pickup::Taken) {
            self.whip_says(WhipBlow::SlipsFree, events);
        }
        true
    }

    /// The whip aimed at the next square: it slips away, pulls her out of a
    /// pit, or finds a monster or nobody.
    // C: part of apply.c use_whip
    fn whip_out(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        let mtmp = self.m_at(at);
        if (self.whip_fumbles() || self.glib()) && self.rn2(5) == 0 {
            let hand = self.body_part(self.player_id, Part::Hand);
            say(events, &Messages::whip_slips_out(hand, self.locale));
            self.dropx(obj, events);
        } else if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::Pit {
            self.whip_from_pit(mtmp, at, events);
        } else if let Some(mtmp) = mtmp {
            self.whip_attacks(mtmp, at, events);
        } else if self.is_airlevel() || self.is_waterlevel() {
            // it must be air -- water checked above
            self.whip_says(WhipBlow::ThinAir, events);
        } else {
            self.whip_says(WhipBlow::Snap, events);
        }
    }

    /// If you're in a pit you are attempting to get out of it: by a big
    /// monster known to be there, a boulder or furniture (the boulder is on
    /// top); a small or medium monster is attacked if there is neither.
    // C: part of apply.c use_whip
    fn whip_from_pit(&mut self, mtmp: Option<ActorId>, at: Coord, events: &mut Vec<GameEvent>) {
        let big = mtmp.filter(|&m| {
            self.mdat(m).is_some_and(bigmonst) && self.canspotmon(&self.arena.actors[m])
        });
        let view = big.map(|m| self.monster_view(m));
        let around = match &view {
            Some(view) => WhipWrap::Mon(view),
            None if self.floor_boulder_at(at).is_some() => WhipWrap::Boulder,
            None if self.level.get_tile(at).is_furniture() => WhipWrap::Something,
            None => match mtmp {
                Some(mtmp) => return self.whip_attacks(mtmp, at, events),
                None => return self.whip_says(WhipBlow::Snap, events),
            },
        };
        say(events, &Messages::you_wrap_your_whip(around, self.locale));
        let proficient = self.whip_proficiency() as u32;
        if proficient != 0 && self.rn2(proficient + 2) != 0 {
            let form = self.youmonst_data().cloned();
            let cc = match (mtmp, form) {
                (Some(_), Some(form)) => self.enexto(at, &form),
                _ => Some(at),
            };
            if let Some(cc) = cc {
                self.whip_says(WhipBlow::OutOfThePit, events);
                // before teleds(), which may put her in another trap
                self.reset_utrap(true, events);
                self.teleds_drag(cc, events);
                self.vision.full_recalc = true;
            }
        } else {
            self.whip_says(WhipBlow::SlipsFree, events);
        }
        if let Some(mtmp) = mtmp.filter(|&m| self.arena.actors.contains_key(m)) {
            self.wakeup(mtmp, true, events);
        }
    }

    /// The whip aimed towards a monster: a concealed one is revealed; the
    /// weapon of a known one is pulled away; any other is attacked.
    // C: part of apply.c use_whip
    fn whip_attacks(&mut self, mtmp: ActorId, at: Coord, events: &mut Vec<GameEvent>) {
        // if monster is unseen, can't attempt to disarm it
        let mut otmp = None;
        if self.canspotmon(&self.arena.actors[mtmp]) {
            otmp = self.arena.actors[mtmp].mon.mw;
        } else {
            self.whip_reveals(mtmp, at, events);
        }
        if let Some(otmp) = otmp {
            self.whip_disarms_mon(mtmp, otmp, events);
        } else {
            let m = &self.arena.actors[mtmp];
            let mimic = m.mon.m_ap_type != MApType::Nothing
                && !self.protection_from_shape_changers()
                && !self.sensemon(m);
            if mimic {
                self.stumble_onto_mimic(mtmp, events);
            } else {
                let line = Messages::you_flick_your_whip(&self.monster_view(mtmp), self.locale);
                say(events, &line);
            }
            if self.whip_proficiency() != 0 && self.force_attack(mtmp, at, false, events) {
                return;
            }
            if !mimic {
                self.whip_says(WhipBlow::Snap, events);
            }
        }
        // regardless of mtmp's weapon or hero's proficiency
        if self.arena.actors.contains_key(mtmp) {
            self.wakeup(mtmp, true, events);
        }
    }

    /// A monster she does not spot: a non-mimic hider comes out of hiding,
    /// and she is told of it unless the map shows it already.
    // C: part of apply.c use_whip
    fn whip_reveals(&mut self, mtmp: ActorId, at: Coord, events: &mut Vec<GameEvent>) {
        self.arena.actors[mtmp].mon.mundetected = false;
        let spotitnow = self.canspotmon(&self.arena.actors[mtmp]);
        if !spotitnow && self.level.remembered_unseen.contains(&at) {
            return;
        }
        let view = spotitnow.then(|| self.monster_view(mtmp));
        let line = Messages::whip_finds(view.as_ref(), self.blind(), self.locale);
        say(events, &line);
        if !spotitnow {
            self.map_invisible(at);
        }
    }

    /// The whip round the weapon `otmp` of a monster: with some skill it
    /// comes free, but not a cursed one.
    // C: part of apply.c use_whip
    fn whip_disarms_mon(&mut self, mtmp: ActorId, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let proficient = self.whip_proficiency();
        let onambuf = self.cxname_observe(otmp);
        let mut gotit = proficient != 0 && (!self.whip_fumbles() || self.rn2(10) == 0);
        let what = self.yname_observe(otmp);
        let around = WhipWrap::Weapon(&what);
        say(events, &Messages::you_wrap_your_whip(around, self.locale));
        if gotit && self.mwelded(Some(otmp)) {
            let item = &self.arena.items[otmp];
            let (one, bknown) = (item.quantity == 1, item.obj.bknown);
            let hand = self.whip_mon_hand(mtmp, otmp);
            let owner = (self.mhis(mtmp), hand.as_str());
            let line = Messages::whip_finds_it_welded(one, owner, bknown, self.locale);
            say(events, &line);
            self.set_bknown(otmp, true);
            gotit = false; // can't pull it free
        }
        match gotit {
            true => self.whip_pulls_free(mtmp, otmp, (proficient, &onambuf), events),
            false => self.whip_says(WhipBlow::SlipsFree, events),
        }
    }

    /// C `mon_hand`: both hands for a two-handed weapon.
    // C: part of apply.c use_whip
    fn whip_mon_hand(&self, mtmp: ActorId, otmp: ItemId) -> String {
        let hand = self.mdat(mtmp).map_or("hand", |d| mbodypart(d, Part::Hand));
        match self.bimanual(Some(otmp)) {
            true => makeplural(hand),
            false => hand.to_string(),
        }
    }

    /// Where the weapon the whip has pulled free goes: to the monster's
    /// feet, to hers, or into her hand.
    // C: part of apply.c use_whip
    fn whip_pulls_free(
        &mut self,
        mtmp: ActorId,
        otmp: ItemId,
        (proficient, onambuf): (i32, &str),
        events: &mut Vec<GameEvent>,
    ) {
        let u = self.hero_coord();
        let hand = self.whip_mon_hand(mtmp, otmp);
        self.obj_extract_self(otmp);
        self.possibly_unwield(mtmp, false, events);
        self.setmnotwielded(mtmp, otmp, events);
        match self.rn2(proficient as u32 + 1) {
            2 => {
                let what = self.yname_observe(otmp);
                let to = Yank::ToFloor(self.surface(u));
                say(events, &Messages::you_yank(&what, to, self.locale));
                self.place_object_with(otmp, u, events);
                self.stackobj(otmp, events);
            }
            3 => self.whip_snatches_it(otmp, onambuf, events),
            _ => {
                let view = self.monster_view(mtmp);
                let from = Yank::From(&view, &hand);
                say(events, &Messages::you_yank(onambuf, from, self.locale));
                let at = self.arena.actors[mtmp].coord;
                self.obj_no_longer_held(otmp, events);
                self.place_object_with(otmp, at, events);
                self.stackobj(otmp, events);
            }
        }
    }

    /// Right into your inventory, a cockatrice corpse too.
    // C: part of apply.c use_whip
    fn whip_snatches_it(&mut self, otmp: ItemId, onambuf: &str, events: &mut Vec<GameEvent>) {
        let what = self.yname_observe(otmp);
        say(
            events,
            &Messages::you_yank(&what, Yank::Snatched, self.locale),
        );
        if !self.u_safe_from_fatal_corpse(otmp) && !self.stone_golem_instead(events) {
            let one = self.arena.items[otmp].quantity == 1 && self.locale == Locale::En;
            let kbuf = match one {
                true => nethacked_i18n::an(onambuf),
                false => onambuf.to_string(),
            };
            say(events, &Messages::snatching_is_fatal(&kbuf, self.locale));
            // it is on the floor of the level if she ends here
            self.place_object_with(otmp, self.hero_coord(), events);
            self.instapetrify(&kbuf, events);
            if self.ending.game.is_some() {
                return;
            }
            self.obj_extract_self(otmp); // life-saved
        }
        let what = self.doname_observe(otmp);
        let drop = Messages::you_drop_potion(&what, false, self.locale);
        self.hold_another_object(otmp, Some(drop), None, events);
    }

    /// C `force_attack(mtmp, pets_too)`: an attack as with the `F` prefix, on
    /// a pet only if `pets_too`. False if the monster evaded.
    // C: uhitm.c force_attack
    pub(crate) fn force_attack(
        &mut self,
        mtmp: ActorId,
        at: Coord,
        pets_too: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let forcefight = pets_too || !tame(&self.arena.actors[mtmp]);
        if !forcefight && self.is_safemon(mtmp) && !self.blade_wants(mtmp) {
            return self.bump_safemon(mtmp, at, events);
        }
        self.do_attack((mtmp, at), forcefight, events)
    }
}
