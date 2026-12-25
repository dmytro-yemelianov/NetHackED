//! A drink from a fountain (fountain.c `drinkfountain`).

use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::Prop;
use nethacked_i18n::objnam::fruitname;
use nethacked_i18n::{FountainLine as Line, Messages};
use nethacked_types::{Buc, ItemClass, Tile};

use crate::detect::Detected;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// C `drinkfountain()`: the hero quaffs from the fountain she stands on.
    // C: fountain.c drinkfountain
    pub(crate) fn drinkfountain(&mut self, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let mgkftn = matches!(
            self.level.get_tile(here),
            Tile::Fountain { blessed: true, .. }
        );
        let fate = self.rnd(30);
        if self.levitation() {
            self.floating_above("fountain", events);
            return;
        }
        if mgkftn && self.luck() >= 0 && fate >= 10 {
            self.magic_fountain(events);
            return;
        }
        if fate < 10 {
            say(events, Line::CoolDraught.text(self.locale));
            self.player_nutrition += self.rnd(10) as i32; // don't choke on water
            self.newuhs(false, events);
            if mgkftn {
                return;
            }
        } else if self.fountain_fate(fate, events) {
            return; // C: done() does not come back
        }
        if self.wish_is_asked() {
            return; // the fountain dries up after the wish
        }
        self.dryup(here, true, events);
    }

    /// The gift of a blessed fountain, which has one.
    // C: part of `drinkfountain` (fountain.c)
    fn magic_fountain(&mut self, events: &mut Vec<GameEvent>) {
        let littleluck = self.luck() < 4;
        say(events, Line::FeelGreat.text(self.locale));
        // blessed restore ability
        let p = &mut self.progress;
        for i in 0..Attr::ALL.len() {
            p.attr_base[i] = p.attr_base[i].max(p.attr_max[i]);
        }
        // gain ability, blessed if "natural" luck is high
        let start = self.rn2(6) as usize; // start at a random attribute
        for ii in 0..Attr::ALL.len() {
            let a = Attr::ALL[(start + ii) % Attr::ALL.len()];
            let msgflg = if littleluck { -1 } else { 0 };
            if self.adjattrib_into(a, 1, msgflg, events) && littleluck {
                break;
            }
        }
        say(events, Line::VaporEscapes.text(self.locale));
        self.exercise(Attr::Wis, true, events);
        let here = self.hero_coord();
        if let Tile::Fountain { blessed, .. } = self.level.get_tile_mut(here) {
            *blessed = false;
        }
    }

    /// What a fountain does to who drinks from it, `fate` from 10 to 30.
    /// True when it killed her.
    // C: part of `drinkfountain` (fountain.c)
    fn fountain_fate(&mut self, fate: u32, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        match fate {
            19 => {
                say(events, Line::SelfKnowledge.text(loc));
                // not modelled: enlightenment(MAGICENLIGHTENMENT), the
                // window of what she learns of herself (M8)
                self.exercise(Attr::Wis, true, events);
                say(events, Line::Subsides.text(loc));
            }
            20 => {
                say(events, Line::Foul.text(loc));
                let num = self.rn1(20, 11);
                self.more_hungry(num, events);
                // not modelled: vomit (M7)
            }
            21 => return self.contaminated(events),
            22 => self.dowatersnakes(events),
            23 => self.dowaterdemon(events),
            24 => self.no_good(events),
            25 => self.image_of_someone(events),
            26 => {
                let detected = self.monster_detect(None, None, events);
                if !matches!(detected, Detected::Something { .. }) {
                    say(events, Line::LikeNothing.text(loc));
                }
                self.exercise(Attr::Wis, true, events);
            }
            27 if !self.fountain_is_looted() => self.dofindgem(events),
            27 | 28 => self.dowaternymph(events),
            29 => {
                say(events, Line::BadBreath.text(loc));
                for mon in self.fmon() {
                    if !self.deadmonster(mon) {
                        self.monflee(mon, 0, false, false, events);
                    }
                }
            }
            30 => self.dogushforth(1, events),
            _ => say(events, Line::Tepid.text(loc)),
        }
        self.ending.game.is_some()
    }

    /// Poisonous water. True when it killed her.
    // C: part of `drinkfountain` (fountain.c)
    fn contaminated(&mut self, events: &mut Vec<GameEvent>) -> bool {
        say(events, Line::Contaminated.text(self.locale));
        if self.poison_resistance() {
            let line = Messages::runoff_from_farm(&fruitname(false), self.locale);
            say(events, &line);
            let dmg = self.rnd(4) as i32;
            return self.losehp(dmg, Killer::an("unrefrigerated sip of juice"), events);
        }
        let (strloss, dmg) = (self.rn1(4, 3), self.rnd(10) as i32);
        if self.poison_strdmg(strloss, dmg, Killer::by("contaminated water"), events) {
            return true;
        }
        self.exercise(Attr::Con, false, events);
        false
    }

    /// Curses some items; more severe than `rndcurse()`.
    // C: part of `drinkfountain` (fountain.c)
    fn no_good(&mut self, events: &mut Vec<GameEvent>) {
        say(events, Line::NoGood.text(self.locale));
        let num = self.rn1(20, 11);
        self.more_hungry(num, events);
        self.exercise(Attr::Con, false, events);
        for obj in self.invent() {
            let Some(o) = self.arena.items.get(obj) else {
                continue;
            };
            if o.class != ItemClass::Coin && o.buc != Buc::Cursed && self.rn2(5) == 0 {
                self.buc_of_lit(obj, Self::curse, events);
            }
        }
    }

    /// The hero sees the invisible from now on.
    // C: part of `drinkfountain` (fountain.c)
    fn image_of_someone(&mut self, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if !self.blind() {
            say(events, &Messages::image_stalking_you(self.you_see(), loc));
            say(events, Line::ButDisappears.text(loc));
        } else if self.invisible() {
            say(events, Line::Transparent.text(loc));
        } else {
            say(events, Line::SelfConscious.text(loc));
            say(events, Line::ThenPasses.text(loc));
        }
        self.hero_props.get_mut(Prop::SeeInvis).intrinsic |= FROMOUTSIDE;
        self.exercise(Attr::Wis, true, events);
    }
}
