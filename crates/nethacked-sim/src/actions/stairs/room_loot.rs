//! The objects of a new level that have a fixed place.

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId;
use nethacked_types::{Buc, Coord};

use crate::mkobj::Birthplace;
use crate::world::SimulationWorld;

/// What a level script's `des.object` says of an object besides its type.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Script {
    /// `buc="not-cursed"`; without it the object keeps the blessing it drew.
    pub(super) not_cursed: bool,
    /// `quantity=`; without it, as many as were drawn.
    pub(super) quan: Option<u32>,
}

impl Script {
    /// `buc="not-cursed"` of the prizes of Sokoban (soko1-1.lua:104-108) and
    /// Mines' End (minend-1.lua:77).
    pub(super) const PRIZE: Self = Script {
        not_cursed: true,
        quan: None,
    };
    /// `quantity=1`.
    pub(super) const ONE: Self = Script {
        not_cursed: false,
        quan: Some(1),
    };
}

impl SimulationWorld {
    /// The old makers' part of C `create_object(o, croom)`: an object a level script names, made like
    /// a random one and changed by what the script says of it. As no script
    /// here gives a name (`!named`), it may be an artifact, and as none gives
    /// a wear, it has none. Nothing if the ruleset leaves the type out.
    ///
    /// Not modelled: what no object here asks for (a species, charges, locks,
    /// traps, contents; M6b, with the level scripts), and the achievement of a
    /// prize, which also never merges (`nomerge`, M8).
    // not modelled: a buried object of a script, `bury_an_obj` (M6b)
    // stands in for C's `des.object` until M6b's levels
    pub(super) fn place_maker_object(
        &mut self,
        otyp: ItemKindId,
        at: Coord,
        script: Script,
        place: Birthplace,
    ) -> Option<ItemId> {
        self.ruleset.item_by_id(otyp)?;
        let id = self.mksobj_in(otyp, true, true, place);
        if script.not_cursed {
            self.uncurse(id);
        }
        let item = &mut self.arena.items[id];
        (item.erosion, item.obj.oeroded2, item.proofed) = (0, 0, false);
        item.obj.greased = false;
        if let Some(quan) = script.quan {
            item.quantity = quan;
            self.set_own_weight(id);
        }
        self.place_object(id, at);
        Some(id)
    }

    /// The object C's `mongets(mtmp, otyp)` (makemon.c, line 2181) makes on the floor,
    /// never an artifact. Nothing if the ruleset leaves the type out.
    ///
    /// Not modelled: its owner (the nemesis, Vlad, Moloch's high priest),
    /// without whom it lies on the floor and what `mongets` does for demons,
    /// lawful minions, princes and players' doubles does not apply (M6b). So
    /// this one is not cited as `mongets` (makemon/belongings.rs).
    pub(super) fn mongets_on_floor(
        &mut self,
        otyp: ItemKindId,
        at: Coord,
        place: Birthplace,
    ) -> Option<ItemId> {
        self.ruleset.item_by_id(otyp)?;
        let id = self.mksobj_in(otyp, true, false, place);
        let item = &mut self.arena.items[id];
        if otyp == ItemKindId::CANDELABRUM_OF_INVOCATION {
            (item.enchantment, item.obj.age) = (0, 0);
            (item.obj.lamplit, item.buc) = (false, Buc::Uncursed);
        } else if otyp == ItemKindId::BELL_OF_OPENING {
            item.buc = Buc::Uncursed;
        }
        self.place_object(id, at);
        Some(id)
    }
}
