//! The work of engraving, a hero's move at a time (engrave.c `engrave`).

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{EngraveLine, Messages};
use nethacked_types::{Buc, Coord, ItemClass, BUFSZ};

use super::{script, DUST, ENGRAVE, ENGR_BLOOD, HEADSTONE, MARK};
use crate::events::GameEvent;
use crate::moveloop::EngraveInfo;
use crate::world::{say, SimulationWorld};

/// What a move of writing did to the stylus.
struct Wear {
    /// It wore out: no more than this can be written.
    truncate: bool,
}

/// The place in `text` after the `rate` characters from `nextc` on that are no
/// spaces.
fn end_of_action(text: &[char], nextc: usize, rate: i32) -> usize {
    let mut left = rate;
    let mut endc = nextc;
    while endc < text.len() && left > 0 {
        left -= i32::from(text[endc] != ' ');
        endc += 1;
    }
    endc
}

impl SimulationWorld {
    /// C `engrave()`: the occupation's next move, of `moveloop.engraving`;
    /// whether there is more to write.
    // C: engrave.c engrave
    pub(crate) fn engrave(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let info = self.moveloop.engraving.clone();
        let (at, loc) = (self.hero_coord(), self.locale);
        let kind = i32::from(info.kind);
        // teleported, or the stylus was taken out of the pack and destroyed
        let lost = info.stylus.is_some_and(|s| !self.invent().contains(&s));
        if info.pos != Some(at) || lost {
            say(events, EngraveLine::UnableToContinue.text(loc));
            return false;
        }
        let firsttime = info.actionct == 0;
        self.moveloop.engraving.actionct += 1;
        let mut text: Vec<char> = info.text.chars().collect();

        // Step 1: compute rate; 2: the last character of this action; 3: the
        // stylus might wear out
        let rate = self.engraving_rate(&info);
        let mut endc = end_of_action(&text, info.nextc, rate);
        let mut truncate = match info.stylus {
            Some(s) if self.dulls(s, kind) => {
                self.dull_stylus(s, endc < text.len(), events).truncate
            }
            Some(s) if kind == MARK => self.spend_ink(s, rate, events).truncate,
            _ => false,
        };

        let rest = (&mut text, info.nextc, &mut endc, &mut truncate);
        self.put_down(at, kind, rest, events);

        if endc < text.len() {
            self.moveloop.engraving.nextc = endc;
            return true; // not yet finished this turn
        }
        if truncate {
            say(events, EngraveLine::CannotWriteMore.text(loc));
        } else if !firsttime {
            // only print this if engraving took multiple actions
            let frosted = self.level.get_tile(at).is_ice();
            let line = Messages::you_finish_engraving(script(kind), frosted, loc);
            say(events, line);
        }
        self.moveloop.engraving = EngraveInfo {
            text: String::new(),
            nextc: 0,
            stylus: None,
            ..self.moveloop.engraving
        };
        false
    }

    /// Writes the letters of `text` from `nextc` to `endc`, as far as there is
    /// room, after what stands at `at`; `truncate` when no more will follow.
    // C: part of `engrave` (engrave.c)
    fn put_down(
        &mut self,
        at: Coord,
        kind: i32,
        (text, nextc, endc, truncate): (&mut Vec<char>, usize, &mut usize, &mut bool),
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let old = self.level.get_engraving(at);
        let mut buf = old.map_or(String::new(), |e| e.text.clone());
        let space_left = (BUFSZ - 1).saturating_sub(buf.len());
        if *endc - nextc > space_left {
            say(events, EngraveLine::RunOutOfRoom.text(loc));
            *endc = nextc + space_left;
            *truncate = true;
        }
        *truncate &= *endc < text.len();
        if *truncate {
            // the input goes no further than the stylus did
            text.truncate(*endc);
            let all: String = text.iter().collect();
            say(events, &Messages::only_able_to_write(&all, loc));
            self.moveloop.engraving.text = all;
        }
        buf.extend(&text[nextc..*endc]);
        let when = self.scheduler.turn as i64 - i64::from(self.moveloop.multi);
        self.make_engr_at(at, &buf, "", when, kind);
        self.engraving_is_read(at);
        events.push(GameEvent::EngravingAdded {
            coord: at,
            text: buf,
        });
    }

    /// The text as her finger or her mind lets it be. No space is added or
    /// removed.
    // C: part of `doengrave` (engrave.c)
    pub(super) fn mix_up_engraving(&mut self, ebuf: &str, kind: i32) -> String {
        let unsteady = matches!(kind, DUST | ENGR_BLOOD);
        let blind = self.blind();
        let hallu = self.hallucination();
        let (confused, stunned) = (self.confusion(), self.stunned());
        let mut mix = |c: char| {
            if c == ' ' {
                return c;
            }
            let wrong = (unsteady && self.rn2(25) == 0)
                || (blind && self.rn2(11) == 0)
                || (confused && self.rn2(7) == 0)
                || (stunned && self.rn2(4) == 0)
                || (hallu && self.rn2(2) == 0);
            match wrong {
                true => char::from(b' ' + self.rnd(96 - 2) as u8), // '!' to '~'
                false => c,
            }
        };
        ebuf.chars().map(&mut mix).collect()
    }

    /// C `dulling_wep`: a weapon that carves with its edge.
    // C: part of `engrave` (engrave.c)
    fn dulls(&self, stylus: ItemId, kind: i32) -> bool {
        let cursed = self.arena.items[stylus].buc == Buc::Cursed;
        matches!(kind, ENGRAVE | HEADSTONE)
            && self.oclass(stylus) == Some(ItemClass::Weapon)
            && (self.otyp(stylus) != Some(K::ATHAME) || cursed)
    }

    /// How many characters she writes in a move.
    // C: part of `engrave` (engrave.c)
    fn engraving_rate(&self, info: &EngraveInfo) -> i32 {
        let kind = i32::from(info.kind);
        let Some(stylus) = info.stylus else {
            return 10;
        };
        let hard = matches!(self.oclass(stylus), Some(ItemClass::Ring | ItemClass::Gem));
        match kind {
            ENGRAVE | HEADSTONE if hard || self.dulls(stylus, kind) => 1, // slow methods
            MARK => (self.spe(stylus) * 2).min(10),                       // one charge / 2 letters
            _ => 10,
        }
    }

    /// The weapon loses a point of enchantment for every two characters: -2
    /// makes 3 characters, -1 makes 5, 0 makes 7. One of a stack is taken off
    /// it, and is in the pack beside it after.
    // C: part of `engrave` (engrave.c)
    fn dull_stylus(&mut self, stylus: ItemId, more: bool, events: &mut Vec<GameEvent>) -> Wear {
        let loc = self.locale;
        let actionct = self.moveloop.engraving.actionct;
        let splitstack = self.arena.items[stylus].quantity > 1;
        if actionct == 1 {
            let whose = match splitstack {
                true => self.yname_observe(stylus),
                false => self.yname2_observe(stylus),
            };
            say(events, &Messages::gets_dull(&whose, splitstack, loc));
        }
        let stylus = match splitstack {
            true => self.splitobj(stylus, 1),
            false => stylus,
        };
        self.moveloop.engraving.stylus = Some(stylus);
        // on the 1st, 3rd, 5th action, unless it writes the last character;
        // but the 1st always costs one
        let (mut truncate, mut dulled) = (false, false);
        if actionct % 2 == 1 {
            let spe = self.spe(stylus);
            if spe <= -3 {
                truncate = true;
            } else if more || actionct == 1 {
                self.set_spe(stylus, spe - 1);
                dulled = true;
            }
        }
        if splitstack {
            self.obj_extract_self(stylus);
            let name = self.doname_observe(stylus);
            let drop_line = Messages::you_drop_one(&name, loc);
            self.hold_another_object(stylus, Some(drop_line), None, events);
        } else if dulled && self.arena.items[stylus].obj.known {
            let line = self.prinv(None, stylus, None, 1);
            say(events, &line);
        }
        Wear { truncate }
    }

    /// The marker's ink for `rate` characters: at least a charge, against
    /// infinite graffiti.
    // C: part of `engrave` (engrave.c)
    fn spend_ink(&mut self, marker: ItemId, rate: i32, events: &mut Vec<GameEvent>) -> Wear {
        let left = self.spe(marker) - (rate / 2).max(1);
        self.set_spe(marker, left.max(0));
        if left <= 0 {
            say(events, EngraveLine::MarkerDriesOut.text(self.locale));
        }
        Wear {
            truncate: left <= 0,
        }
    }
}
