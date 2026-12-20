//! The seams of M5a (X1): what a stub does on entry. With feature `oracle` it
//! records its name, so that a replay can count the calls that enter a stub of
//! another card; without it, nothing.

use crate::world::SimulationWorld;

/// The names of the stubs entered, in order, each with the draws the tape had
/// given when it was entered (feature `oracle`).
#[cfg(feature = "oracle")]
#[derive(Debug, Default)]
pub(crate) struct StubLog(std::sync::Mutex<Vec<(&'static str, usize)>>);

#[cfg(feature = "oracle")]
impl Clone for StubLog {
    fn clone(&self) -> Self {
        Self(std::sync::Mutex::new(self.0.lock().unwrap().clone()))
    }
}

impl SimulationWorld {
    /// The first line of every stub's body. `name` is the C function.
    #[cfg(feature = "oracle")]
    #[inline]
    pub(crate) fn entered_stub(&self, name: &'static str) {
        let at = self.replay.tape.taken();
        self.replay.entered.0.lock().unwrap().push((name, at));
    }

    /// The first line of every stub's body. `name` is the C function.
    #[cfg(not(feature = "oracle"))]
    #[inline(always)]
    pub(crate) fn entered_stub(&self, _name: &'static str) {}

    /// The stubs entered since the last call, oldest first (feature `oracle`).
    #[cfg(feature = "oracle")]
    pub fn take_entered_stubs(&mut self) -> Vec<&'static str> {
        let log = self.take_entered_stubs_at();
        log.into_iter().map(|(name, _)| name).collect()
    }

    /// Whether one of this level's rooms is a shop, a temple or a vault, where a replay names the stubs
    /// of [`M5C_STUBS`] it entered (gate 0 of M5c). Elsewhere they are not named, so the suites from
    /// before M5c keep their attribution. Not all of them are idle there: `dosounds` draws on a level
    /// with a fountain, and `domove`, `mklev`, `somexy`, `lookaround`, the stairway functions and
    /// `u_on_*` act on every level; a difference after one of them there is the replaying card's
    /// (feature `oracle`).
    #[cfg(feature = "oracle")]
    pub fn m5c_level(&self) -> bool {
        use nethacked_dungeon::room::rtype::{SHOPBASE, TEMPLE, VAULT};
        let rooms = self.level.rooms.iter();
        rooms
            .map(|r| r.rtype)
            .any(|t| t == VAULT || t == TEMPLE || t >= SHOPBASE)
    }

    /// [`Self::take_entered_stubs_at`], without the stubs of [`M5C_STUBS`] unless `m5c_level`
    /// ([`Self::m5c_level`] of the world before the call): a difference after one of them is excused
    /// as its card's only on a level with a shop, a temple or a vault (feature `oracle`).
    #[cfg(feature = "oracle")]
    pub fn take_entered_stubs_but_m5c(&mut self, m5c_level: bool) -> Vec<(&'static str, usize)> {
        let mut log = self.take_entered_stubs_at();
        if !m5c_level {
            log.retain(|(name, _)| M5C_STUBS.binary_search(name).is_err());
        }
        log
    }

    /// [`Self::take_entered_stubs`], each with the draws the tape had given
    /// when the stub was entered (feature `oracle`).
    #[cfg(feature = "oracle")]
    pub fn take_entered_stubs_at(&mut self) -> Vec<(&'static str, usize)> {
        std::mem::take(&mut *self.replay.entered.0.lock().unwrap())
    }
}

/// The stubs X1 wrote for the cards of M5c: a replay that reaches one is compared up to it and the
/// rest is replayed by the card (F1, F2).
#[cfg(feature = "oracle")]
pub const M5C_STUBS: &[&str] = &[
    "Is_branchlev",
    "add_damage",
    "addtobill",
    "addupbill",
    "after_shk_move",
    "alter_cost",
    "append_price_quote",
    "avoid_running_into_trap_or_liquid",
    "bill_dummy_object",
    "billable",
    "block_door",
    "block_entry",
    "cad",
    "check_shop_obj",
    "check_special_room",
    "check_unpaid",
    "clear_level_structures",
    "clear_no_charge",
    "clear_no_charge_pets",
    "clearpriests",
    "contained_cost",
    "costly_alteration",
    "could_move_onto_boulder",
    "crawl_destination",
    "discard_damage_owned_by",
    "do_mkroom",
    "doinvbill",
    "domove",
    "doname_with_price",
    "donate_gold",
    "dopay",
    "dosounds",
    "end_running",
    "fill_ordinary_room",
    "findtravelpath",
    "finish_paybill",
    "fix_shop_damage",
    "forget_temple_entry",
    "gd_move",
    "gem_learned",
    "get_cost",
    "get_cost_of_shop_item",
    "get_iter_mons",
    "get_pricing_units",
    "ghod_hitsu",
    "globby_bill_fixup",
    "grddead",
    "hot_pursuit",
    "impact_drop",
    "intemple",
    "invault",
    "lookaround",
    "make_angry_shk",
    "make_engr_at",
    "make_happy_shk",
    "make_happy_shoppers",
    "mk_roamer",
    "mklev",
    "mkstairs",
    "money2u",
    "occupied",
    "pay_for_damage",
    "paybill",
    "paygd",
    "pick_pick",
    "picked_container",
    "place_branch",
    "pri_move",
    "price_quote",
    "priest_talk",
    "record_price_quote",
    "remote_burglary",
    "restpriest",
    "restshk",
    "sellobj",
    "sellobj_state",
    "set_move_cmd",
    "set_residency",
    "setpaid",
    "shk_chat",
    "shk_fixes_damage",
    "shk_move",
    "shk_names_obj",
    "shkcatch",
    "shkgone",
    "shop_object",
    "somexy",
    "stairway_add",
    "stairway_find",
    "stairway_find_dir",
    "stairway_find_special_dir",
    "stairway_free_all",
    "stock_room",
    "stolen_value",
    "subfrombill",
    "u_on_dnstairs",
    "u_on_sstairs",
    "u_on_upstairs",
    "u_rooted",
    "uleftvault",
    "unpaid_cost",
    "watch_dig",
];
