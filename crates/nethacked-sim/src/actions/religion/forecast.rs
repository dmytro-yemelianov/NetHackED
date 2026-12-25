//! What a prayer begun now would bring, for the handbook's calculator: the branches of
//! `can_pray`, `prayer_done`, `pleased` and `angrygods`, with no message and no draw made.
//! Each step asks the function the game itself asks.

use nethacked_types::Alignment;
use serde::Serialize;

use super::pleased::LowStanding;
use super::prayer::Branch;
use super::{Favor, Mend, Wrath};
use crate::world::SimulationWorld;

/// What the prayer meets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Moloch's altar outside Gehennom: laughter, and nothing else.
    Moloch,
    /// No god helps in Gehennom.
    Gehennom,
    TooSoon,
    /// Water on another god's altar: her own god takes the prayer as too soon.
    WaterAbroad,
    Angry,
    /// Another god's altar: pleased, but not her deity.
    NotYourGod,
    Pleased,
    /// An undead form's, which the calculator does not make.
    Undead,
}

/// The things that may happen. Each is `ways` of `of` draws; with `of` at 0 a draw that
/// Luck bends decides, and only the list is known.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Chances<T> {
    pub of: u32,
    pub outcomes: Vec<(T, u32)>,
}

impl<T: PartialEq + Copy> Chances<T> {
    fn counted(draws: impl Iterator<Item = T>) -> Self {
        let mut outcomes: Vec<(T, u32)> = Vec::new();
        let mut of = 0;
        for drawn in draws {
            of += 1;
            match outcomes.iter_mut().find(|o| o.0 == drawn) {
                Some(o) => o.1 += 1,
                None => outcomes.push((drawn, 1)),
            }
        }
        Chances { of, outcomes }
    }

    fn uncounted(mut list: Vec<T>) -> Self {
        list.dedup();
        let outcomes = list.into_iter().map(|o| (o, 0)).collect();
        Chances { of: 0, outcomes }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrayerForecast {
    pub verdict: Verdict,
    /// C `can_pray(FALSE)`: the prayer is safe.
    pub safe: bool,
    /// What the water on the altar turns to: `true` holy, `false` unholy.
    pub water: Option<bool>,
    /// The anger that follows.
    pub wrath: Option<Chances<Wrath>>,
    /// The anger may also not come.
    pub wrath_may_spare: bool,
    pub mend: Option<Chances<Mend>>,
    /// The share of the prayers that end with a favor, and which.
    pub favor_share: Option<(u32, u32)>,
    pub favor: Option<Chances<Favor>>,
}

impl SimulationWorld {
    /// What a prayer of this hero, here and now, would bring. It changes the world as the
    /// way to the answer does, so ask a world made for the question.
    // C: pray.c prayer_done
    pub fn prayer_forecast(&mut self) -> PrayerForecast {
        let safe = self.can_pray(false, &mut Vec::new());
        let mut said = PrayerForecast {
            verdict: Verdict::Moloch,
            safe,
            water: None,
            wrath: None,
            wrath_may_spare: false,
            mend: None,
            favor_share: None,
            favor: None,
        };
        if self.prays_to_moloch() {
            self.adjalign_now(-2);
            if !self.inhell() {
                return said;
            }
        }
        self.foretell_branch(&mut said);
        said
    }

    // C: part of `prayer_done` (pray.c)
    fn foretell_branch(&mut self, said: &mut PrayerForecast) {
        let ours = self.hero_alignment();
        let cross = self.on_altar() && ours != self.gods.p_aligntyp;
        let mut events = Vec::new();
        match self.prayer_branch() {
            Branch::Undead => said.verdict = Verdict::Undead,
            Branch::Gehennom => {
                said.verdict = Verdict::Gehennom;
                said.wrath_may_spare = !self.surely_angry_below();
                said.wrath = Some(self.foretell_wrath(ours));
            }
            branch @ (Branch::TooSoon | Branch::Naughty) => {
                if cross && self.water_prayer(false, &mut events) {
                    said.water = Some(false);
                }
                if branch == Branch::TooSoon {
                    said.verdict = Verdict::TooSoon;
                    self.foretell_upset(said);
                } else {
                    said.verdict = Verdict::Angry;
                    said.wrath = Some(self.foretell_wrath(ours));
                }
            }
            Branch::CrossAligned => {
                if self.water_prayer(false, &mut events) {
                    (said.verdict, said.water) = (Verdict::WaterAbroad, Some(false));
                    self.foretell_upset(said);
                } else {
                    said.verdict = Verdict::NotYourGod;
                }
            }
            Branch::Coaligned => {
                if self.on_altar() && self.water_prayer(true, &mut events) {
                    said.water = Some(true);
                }
                said.verdict = Verdict::Pleased;
                self.foretell_pleased(said);
            }
        }
    }

    // C: part of `prayer_done` (pray.c)
    fn foretell_upset(&mut self, said: &mut PrayerForecast) {
        let ours = self.hero_alignment();
        self.change_luck(-3);
        self.hold_grudge(ours);
        said.wrath = Some(self.foretell_wrath(ours));
    }

    // C: part of `angrygods` (pray.c)
    fn foretell_wrath(&self, resp_god: Alignment) -> Chances<Wrath> {
        let bound = self.maxanger(self.answering_god(resp_god));
        Chances::counted((0..bound).map(|anger| self.wrath_of(anger)))
    }

    // C: part of `pleased` (pray.c)
    fn foretell_pleased(&mut self, said: &mut PrayerForecast) {
        let trouble = self.in_trouble();
        if self.alignment_record < 2 && trouble <= 0 {
            self.adjalign_now(1);
        }
        let share = match self.favor_without_mending(trouble) {
            Some(pat) => (u32::from(pat), 1),
            None => self.foretell_mend(trouble, said),
        };
        if share.0 > 0 {
            said.favor_share = Some(share);
            let favors = (0..self.favor_bound()).map(|x| self.favor_of(x));
            said.favor = Some(Chances::counted(favors));
        }
    }

    /// Fills in what is mended; the share of the draws that a favor follows.
    // C: part of `pleased` (pray.c)
    fn foretell_mend(&self, trouble: i32, said: &mut PrayerForecast) -> (u32, u32) {
        let bound = self.action_bound();
        let actions = (1..=bound as i32).map(|x| self.capped_action(x));
        let (mend, favored) = match self.low_standing() {
            None => {
                let favored = actions.clone().filter(|&a| Self::favor_follows(a)).count();
                let mends = actions.map(|a| Self::mend_of(a, trouble));
                (Chances::counted(mends), favored as u32)
            }
            Some(LowStanding::Worst) => {
                let mends = actions.map(|_| Self::mend_of(1, trouble));
                (Chances::counted(mends), 0)
            }
            Some(LowStanding::LuckDecides) => {
                let both = [0, 1].map(|a| Self::mend_of(a, trouble));
                (Chances::uncounted(both.to_vec()), 0)
            }
        };
        if trouble != 0 {
            said.mend = Some(mend);
        }
        (favored, bound)
    }
}
