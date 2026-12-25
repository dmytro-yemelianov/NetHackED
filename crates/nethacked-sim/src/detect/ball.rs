//! The crystal ball (C `detect.c` `use_crystal_ball`), and what only it does:
//! `furniture_detect`, `level_distance`.

use nethacked_arena::ItemId;
use nethacked_data::symbols::cmap::{S_fountain, S_upstair};
use nethacked_data::symbols::{MAP_SYMS, MONSTER_CLASS_SYMS};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::Posed;
use nethacked_i18n::{BallOops, BallPlace, BallSight, CrystalBallLine, LevelDistance};
use nethacked_i18n::{BrowseGoal, Messages};
use nethacked_types::{Buc, Coord, COLNO, ROWNO};

use super::gold::Detected;
use super::{TER_DETECT, TER_MAP, TER_MON, TER_OBJ, TER_TRP};
use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::helpless::{MultiReason, NoMoveMsg};
use crate::question::{BrowseView, ItemsAsk};
use crate::splev::being::def_char_to_objclass;
use crate::uhitm::Shown;
use crate::world::{maybe_half_phys, say, SimulationWorld};
use nethacked_arena::DLevel;

impl SimulationWorld {
    /// She looks into the ball: it hurts a dull mind, a hallucinating one sees
    /// colours, and others are asked what they look for.
    // C: detect.c use_crystal_ball
    pub(crate) fn use_crystal_ball(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let (spe, buc) = (self.arena.items[obj].enchantment, self.arena.items[obj].buc);
        let charged = spe > 0;
        if self.blind() {
            let it = self.the_xname_observe(obj);
            return say(events, &Messages::too_bad_cannot_see(&it, self.locale));
        }
        let oops = match buc {
            _ if self.is_quest_artifact(obj) => 8,
            Buc::Blessed => 16,
            _ => 20,
        };
        let int = self.acurr(Attr::Int);
        if charged && (buc == Buc::Cursed || self.rnd(oops) as i32 > int) {
            return self.ball_misfires(obj, int, events);
        }
        if self.hallucination() {
            return self.ball_is_groovy(obj, spe.into(), events);
        }
        say(events, CrystalBallLine::MayLookFor.text(self.locale));
        let prompt = CrystalBallLine::WhatDoYouLookFor
            .text(self.locale)
            .to_owned();
        self.ask_items(ItemsAsk::CrystalBall { obj }, prompt, Vec::new());
    }

    fn ball_does(&mut self, obj: ItemId, oops: BallOops, events: &mut Vec<GameEvent>) {
        let who = self.tobjnam_en(obj, oops.verb());
        say(events, &Messages::ball_oops(&who, oops, self.locale));
    }

    /// The ball is too much for her.
    // C: part of detect.c use_crystal_ball
    fn ball_misfires(&mut self, obj: ItemId, int: i32, events: &mut Vec<GameEvent>) {
        let impair = self.rnd((100 - 3 * int) as u32);
        let kept = self.oartifact(obj).is_some() || self.arena.items[obj].buc == Buc::Blessed;
        let timers = &self.hero.afflictions.transient;
        let (confused, blinded, hallu) = (timers.confused, timers.blinded, timers.hallucinating);
        match self.rnd(if kept { 4 } else { 5 }) {
            1 => self.ball_does(obj, BallOops::TooMuch, events),
            2 => {
                self.ball_does(obj, BallOops::Confuses, events);
                self.make_confused(confused + impair, false, events);
            }
            3 if !self.resists_blnd_hero() => {
                self.ball_does(obj, BallOops::DamagesVision, events);
                self.make_blinded(blinded + impair, false, events);
                if !self.blind() {
                    say(events, Messages::vision_quickly_clears(self.locale));
                }
            }
            3 => {
                self.ball_does(obj, BallOops::AssaultsVision, events);
                say(events, CrystalBallLine::Unaffected.text(self.locale));
            }
            4 => {
                self.ball_does(obj, BallOops::ZapsMind, events);
                self.make_hallucinated(hallu + impair, false, events);
            }
            _ => {
                self.ball_does(obj, BallOops::Explodes, events);
                self.useup(obj);
                // physical damage cause by the shards and force
                let dam = self.rnd(30) as i32;
                let dam = maybe_half_phys(dam, self.half_physical_damage());
                self.losehp(dam, Killer::an("exploding crystal ball"), events);
                return;
            }
        }
        self.consume_obj_charge(obj, true, events);
    }

    /// C `nomul(-turns)` of a hero who gazes, with no line at its end.
    // C: part of detect.c use_crystal_ball
    fn gaze(&mut self, turns: u32, reason: MultiReason) {
        self.nomul_wake(turns, false);
        self.moveloop.multi_reason = Some(reason);
        self.moveloop.nomovemsg = Some(NoMoveMsg::Silent);
    }

    /// What a hallucinating hero sees in it.
    // C: part of detect.c use_crystal_ball
    fn ball_is_groovy(&mut self, obj: ItemId, spe: i32, events: &mut Vec<GameEvent>) {
        let turns = self.rnd(if spe > 0 { 4 } else { 2 });
        self.gaze(turns, MultiReason::GazingIntoAMagicEightBall);
        let loc = self.locale;
        if spe <= 0 {
            say(events, CrystalBallLine::FunkyHaze.text(loc));
            if spe < 0 {
                self.ball_implodes(obj, events);
            }
            return;
        }
        let see = self.you_see();
        match self.rnd(6) {
            1 => say(events, CrystalBallLine::GroovyGlobs.text(loc)),
            2 if self.poly_gender() == 1 => say(events, CrystalBallLine::WhoaBabe.text(loc)),
            2 => say(events, CrystalBallLine::WhoaDude.text(loc)),
            3 => say(events, CrystalBallLine::SinisterLight.text(loc)),
            4 => say(events, &Messages::ball_shows(see, BallSight::Goldfish, loc)),
            5 => say(
                events,
                &Messages::ball_shows(see, BallSight::Snowflakes, loc),
            ),
            _ => say(events, CrystalBallLine::Kaleidoscope.text(loc)),
        }
        self.consume_obj_charge(obj, true, events);
    }

    /// A ball that was cancelled is destroyed when she uses it.
    // C: part of detect.c use_crystal_ball (`implode`)
    fn ball_implodes(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        self.ball_does(obj, BallOops::Implodes, events);
        self.useup(obj);
    }

    /// She named what she looks for; `None`: Escape. A space is a ghost.
    // C: part of detect.c use_crystal_ball
    pub(crate) fn crystal_ball_looks(
        &mut self,
        obj: ItemId,
        symbol: Option<char>,
        events: &mut Vec<GameEvent>,
    ) {
        let symbol = symbol.filter(|ch| !matches!(ch, '\r' | '\n' | '\u{1b}' | '\0'));
        let Some(ch) = symbol else {
            return say(events, Messages::never_mind(self.locale));
        };
        let spe = self.arena.items[obj].enchantment;
        let it = self.the_xname_observe(obj);
        say(events, &Messages::peer_into(&it, self.locale));
        let turns = self.rnd(if spe > 0 { 10 } else { 2 });
        self.gaze(turns, MultiReason::GazingIntoACrystalBall);
        if spe <= 0 {
            say(events, CrystalBallLine::Unclear.text(self.locale));
            if spe < 0 {
                self.ball_implodes(obj, events);
            }
            return;
        }
        self.makeknown(K::CRYSTAL_BALL);
        self.consume_obj_charge(obj, true, events);
        let detected = self.ball_detects(ch, events);
        if let Detected::Something { .. } = detected {
            return;
        }
        if self.rn2(100) == 0 {
            // make them nervous
            let see = self.you_see();
            let line = Messages::ball_shows(see, BallSight::WizardGazing, self.locale);
            say(events, &line);
        } else {
            say(events, CrystalBallLine::Unclear.text(self.locale));
        }
    }

    /// The detection of what the symbol stands for, or a far place.
    // not modelled: the player's own symbol of boulders (options, M8)
    // C: part of detect.c use_crystal_ball
    fn ball_detects(&mut self, ch: char, events: &mut Vec<GameEvent>) -> Detected {
        let ch = if ch == ']' { 'm' } else { ch }; // DEF_MIMIC_DEF, DEF_MIMIC
        let monster = MONSTER_CLASS_SYMS.iter().any(|sym| sym.symbol == ch);
        // furniture before objects: '_' finds altars, no iron chains
        if def_char_is_furniture(ch) {
            self.furniture_detect(events);
        } else if let Some(class) = def_char_to_objclass(ch) {
            return self.object_detect(None, Some(class), events);
        } else if monster {
            return self.monster_detect(None, Some(ch), events);
        } else if ch == '^' {
            let detected = self.trap_detect(false, events);
            if let Detected::Nothing(line) = &detected {
                self.strange_line(line, events);
            }
            return detected;
        } else {
            let t = &self.dungeon.topology;
            let places = [
                (BallPlace::Delphi, t.oracle_level),
                (BallPlace::MedusasLair, t.medusa_level),
                (BallPlace::Castle, t.stronghold_level),
                (BallPlace::WizardsTower, t.wiz1_level),
            ];
            let (place, at) = places[self.rn2(places.len() as u32) as usize];
            let (see, how) = (self.you_see(), self.level_distance(at));
            say(events, &Messages::ball_place(see, place, how, self.locale));
        }
        Detected::Something { known: true }
    }

    /// How far the level is, above or below.
    // C: detect.c level_distance
    fn level_distance(&mut self, at: DLevel) -> LevelDistance {
        use LevelDistance as D;
        let uz = self.u_uz();
        let ll = self.depth(uz) - self.depth(at);
        let far = ll != 0 && ll.abs() > 8 + self.rn2(3) as i32;
        let away = ll.abs() > 1;
        match (uz.dnum == at.dnum, ll.signum()) {
            (false, 0) => D::InTheDistance,
            (false, _) if far => D::FarAway,
            (false, -1) if away => D::AwayBelow,
            (false, _) if away => D::AwayAbove,
            (false, _) => D::InTheDistance,
            (true, 0) => D::Near,
            (true, -1) if far => D::FarBelow,
            (true, -1) if away => D::Below,
            (true, -1) => D::JustBelow,
            (true, _) if far => D::FarAbove,
            (true, _) if away => D::Above,
            (true, _) => D::JustAbove,
        }
    }

    /// The map symbol of furniture that shows at `at` where there is none.
    // C: part of detect.c furniture_detect
    fn shows_false_furniture(&self, at: Coord, shown: Shown) -> bool {
        let sym = match shown {
            Shown::Posed(Posed::Furniture(sym)) => Some(sym as usize),
            Shown::Cmap(_) if self.level.memory.contains_key(&at) => {
                let ground = self
                    .level
                    .last_seen
                    .get(&at)
                    .and_then(|saw| saw.ground.as_ref());
                ground.map(|ground| ground.sym as usize)
            }
            _ => None,
        };
        let hero = at == self.hero_coord() && self.canspotself();
        !hero && sym.is_some_and(|sym| (S_upstair..=S_fountain).contains(&sym))
    }

    /// Whether the map shows the ground of `at` and nothing over it.
    // C: part of detect.c furniture_detect
    fn shows_the_ground(&self, at: Coord, shown: Shown) -> bool {
        let covered = (at == self.hero_coord() && self.canspotself())
            || (self.cansee(at) && self.shown_region(at).is_some());
        matches!(shown, Shown::Cmap(_))
            && !covered
            && self.remembered_glyph(at) == Some(self.terrain_glyph(at))
    }

    /// The map shows all furniture of the level.
    // C: detect.c furniture_detect
    fn furniture_detect(&mut self, events: &mut Vec<GameEvent>) {
        let _ = self.unconstrain_map();
        let (mut found, mut revealed) = (false, false);
        let squares = (0..ROWNO).flat_map(|y| (1..COLNO).map(move |x| (x, y)));
        for at in squares.map(|(x, y)| Coord::new_unchecked(x, y)) {
            let shown = self.glyph_at(at);
            if self.level.get_tile(at).is_furniture() {
                found = true;
                revealed |= !self.shows_the_ground(at, shown);
                self.magic_map_background(at);
                self.update_lastseentyp(at.x as i32, at.y as i32);
            } else if self.shows_false_furniture(at, shown) {
                (found, revealed) = (true, true);
                let mon = self.m_at(at).filter(|m| *m != self.player_id);
                if let Some(mon) = mon.filter(|_| matches!(shown, Shown::Posed(_))) {
                    self.seemimic(mon, events);
                }
                if !mon.is_some_and(|m| self.canspotmon(&self.arena.actors[m])) {
                    self.map_invisible(at);
                }
            }
        }
        if !revealed {
            say(events, Messages::no_furniture_shown(!found, self.locale));
        } else {
            let view = BrowseView {
                ter_typ: TER_DETECT | TER_MAP | TER_TRP | TER_OBJ | TER_MON,
                ..BrowseView::default()
            };
            self.browse_map(view, BrowseGoal::Location.text(self.locale));
        }
        self.map_redisplay();
    }
}

/// Whether `ch` is the symbol of furniture, stairs to fountain.
// C: drawing.c def_char_is_furniture
fn def_char_is_furniture(ch: char) -> bool {
    MAP_SYMS[S_upstair..=S_fountain]
        .iter()
        .any(|sym| sym.symbol == ch)
}
