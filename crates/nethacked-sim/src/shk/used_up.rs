//! The window of what the hero used up and has not paid for (`I x`).

use nethacked_i18n::Messages;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `doinvbill(1)`: the window's lines, an empty one where C has it: each object used
    /// up, whole or in part, the other debt and the total. Empty without a shopkeeper.
    // C: shk.c doinvbill
    pub fn used_up_window(&mut self) -> Vec<String> {
        let shkp = self.shop_keeper(self.hero_rooms.ushops[0]);
        let Some(eshkp) = shkp
            .filter(|&s| self.inhishop(s))
            .and_then(|s| self.eshk(s))
        else {
            return Vec::new();
        };
        let (bill, debit) = (eshkp.bill.clone(), eshkp.debit);
        let mut lines = vec![Messages::used_up_title(self.locale).into(), String::new()];
        let mut totused = 0;
        for bp in &bill {
            // not modelled: impossible("Bad shopkeeper administration.") (the interface, M8)
            let Some(obj) = self.bp_to_obj(bp) else {
                return Vec::new();
            };
            let oquan = self.arena.items[obj].quantity;
            if !bp.useup && bp.bquan <= i64::from(oquan) {
                continue;
            }
            let uquan = if bp.useup {
                bp.bquan
            } else {
                bp.bquan - i64::from(oquan)
            };
            let thisused = bp.price * uquan;
            totused += thisused;
            self.arena.items[obj].quantity = u32::try_from(uquan).unwrap_or(oquan);
            self.move_ctx.suppress_price += 1; // suppress "(unpaid)" suffix
            let name = self.doname(obj);
            self.move_ctx.suppress_price -= 1;
            self.arena.items[obj].quantity = oquan;
            lines.push(self.cost_row('x', &name, thisused));
        }
        if debit != 0 {
            // additional shop debt which has no itemization available
            if totused != 0 {
                lines.push(String::new());
            }
            totused += debit;
            // C's GOLD_SYM
            lines.push(self.cost_row('$', Messages::usage_fees(self.locale), debit));
        }
        let unit = self.currency(totused);
        let total = u32::try_from(totused).unwrap_or(0);
        lines.push(String::new());
        lines.push(Messages::total_cost(total, &unit, self.locale));
        lines
    }

    /// `xprname` of a row with a price; without one, the name alone.
    // C: invent.c xprname
    fn cost_row(&mut self, letter: char, name: &str, cost: i64) -> String {
        if cost == 0 {
            return format!("{letter} - {name}");
        }
        let unit = self.currency(cost);
        Messages::cost_line(letter, name, u32::try_from(cost).unwrap_or(0), &unit)
    }
}
