//! The dumplog (C `end.c dump_everything`, then `really_done`'s lines), the
//! text [`EndSummary::dumplog`](crate::EndSummary) carries.

use nethacked_i18n::Messages;
use nethacked_sim::{EndHow, GameEnd};
use nethacked_types::{Alignment, Locale};

use crate::endpages::{
    attributes_page, conduct_page, genocided, genocided_page, overview_page, vanquished_page,
};
use crate::rip::{death_text, hero_name, summary, tombstone};
use crate::save::Greeting;
use crate::session::AgentSession;
use crate::status::{lines_of, COLNO};

impl AgentSession {
    // C: end.c dump_everything, then really_done's dumplog lines
    pub(crate) fn dumplog(&self, end: &GameEnd) -> String {
        let w = self.world();
        let loc = w.locale;
        let mut out = vec![
            format!("NetHackED {}", env!("CARGO_PKG_VERSION")),
            String::new(),
        ];
        let date = date_text(self.end_context.date);
        out.extend([Messages::dump_dates(&date, &date, loc), String::new()]);
        out.extend([self.who(), String::new()]);
        out.extend(self.screen().to_text().lines().map(str::to_string));
        out.extend(lines_of(w, COLNO, false, false));
        out.push(String::new());
        out.extend(self.messages());
        out.extend([
            String::new(),
            Messages::dump_heading("inventory", loc).into(),
        ]);
        out.extend(self.inventory_page());
        out.extend(attributes_page(w, end));
        out.push(String::new());
        out.extend(conduct_page(w));
        out.push(String::new());
        out.extend(overview_page(w, end));
        out.push(String::new());
        out.extend(or_none(
            vanquished_page(w),
            w.vanquished().is_empty(),
            "no_vanquished",
            loc,
        ));
        out.push(String::new());
        out.extend(or_none(
            genocided_page(w),
            genocided(w).is_empty(),
            "no_genocided",
            loc,
        ));
        out.push(String::new());
        if end.how <= EndHow::Genocided {
            out.push(Messages::dump_heading("game_over", loc).into());
            let gold = i64::from(w.player_gold);
            let year = self.end_context.year;
            out.extend(tombstone(&hero_name(w), gold, &death_text(w), year, loc));
            out.push(String::new());
        }
        out.extend(summary(w, end));
        let mut text = out.join("\n");
        text.push('\n');
        text
    }

    /// C `dump_everything`: "%s, %s %s %s %s" (name, alignment, race, role;
    /// the generated data keeps no gender adjective).
    fn who(&self) -> String {
        let w = self.world();
        let g = Greeting::of(w);
        let align = w.arena.actors.get(w.player_id).map(|p| p.alignment);
        let align = nethacked_i18n::t_align(align.unwrap_or(Alignment::Neutral), w.locale);
        format!("{}, {} {} {}", g.name, align.to_lowercase(), g.race, g.role)
    }
}

fn or_none(page: Vec<String>, none: bool, key: &str, loc: Locale) -> Vec<String> {
    if none {
        vec![Messages::dump_heading(key, loc).into()]
    } else {
        page
    }
}

/// yyyymmdd as yyyy-mm-dd.
fn date_text(date: u32) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date / 10_000,
        date / 100 % 100,
        date % 100
    )
}
