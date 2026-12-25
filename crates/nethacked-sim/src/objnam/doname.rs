//! C `doname` (N2) for a hero who looks at the object.

use nethacked_arena::ItemId;
use nethacked_i18n::objnam::{self, ObjView};

use crate::world::SimulationWorld;

/// What stands for the unit of an unpaid price while a name is made, so that
/// C's `currency()` is drawn only by a name that prints the price.
const PRICE_MARK: &str = "\u{1}";

impl SimulationWorld {
    /// C `doname(obj)` with what it does to the object, as `xname_observe`.
    /// `doname` gives the same text and stores nothing.
    // C: objnam.c doname
    pub fn doname_observe(&mut self, id: ItemId) -> String {
        self.observe_for_name(id);
        self.doname_drawn(id)
    }

    /// C `doname(obj)` of what the hero knows now, with the `currency()` of
    /// its price (objnam.c:1658), a hallucinating hero's draw.
    // C: objnam.c doname
    pub(crate) fn doname_drawn(&mut self, id: ItemId) -> String {
        let view = self.obj_view(id);
        let locale = self.locale;
        self.priced(view, |v| objnam::doname(v, locale))
    }

    /// `name` of `view`, and C `currency(quotedprice)` (objnam.c:1658) for
    /// the unit of the price if `name` prints it: a hallucinating hero's
    /// `rn2(21)`.
    // C: invent.c currency
    pub(crate) fn priced(
        &mut self,
        mut view: ObjView,
        name: impl FnOnce(&ObjView) -> String,
    ) -> String {
        let hallu = self.hallucination();
        let Some((_, price, unit)) = view.unpaid.as_mut().filter(|_| hallu) else {
            return name(&view);
        };
        let price = *price;
        *unit = PRICE_MARK.into();
        let text = name(&view);
        if !text.contains(PRICE_MARK) {
            return text;
        }
        let unit = self.currency(price);
        text.replace(PRICE_MARK, &unit)
    }

    /// The price a shop asks for `obj` as `doname_with_price` ends in it; a
    /// hallucinating hero is told it in a random currency.
    // C: objnam.c doname_with_price
    pub(crate) fn asked_price(&mut self, obj: ItemId) -> String {
        let mut asked = 0;
        let suffix = self.shop_price_suffix(obj, |_, price| {
            asked = price;
            PRICE_MARK.to_string()
        });
        if asked == 0 {
            return suffix;
        }
        let unit = self.currency(asked);
        suffix.replace(PRICE_MARK, &unit)
    }

    /// The number `doname` prints for `id` (a plus or minus, or the charges),
    /// as the hero knows it; none when `doname` prints none.
    // C: objnam.c doname_base
    // not modelled: a lit candle's turns left, by `peek_timer`, and who is
    // on a leash, by `find_mid` (M8)
    pub fn doname_number(&self, id: ItemId) -> Option<i32> {
        objnam::doname_number(&self.obj_view(id))
    }
}
