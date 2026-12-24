//! The timers themselves and their queue, in C's `insert_timer` order.

use nethacked_types::Coord;

use super::*;

/// Callback identity, independent of species and display name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectTimerKind {
    RotCorpse,
    ReviveMonster,
    /// C `ROT_ORGANIC`: a buried object rots away.
    RotOrganic,
    /// C `ZOMBIFY_MON`.
    ZombifyMon,
    /// C `MELT_ICE_AWAY`, the one timer of a square.
    MeltIceAway,
    /// C `BURN_OBJECT`: a lit lamp or candle burns its fuel.
    BurnObject,
    // not modelled: HATCH_EGG, FIG_TRANSFORM and SHRINK_GLOB have their kinds
    // and no caller or callback yet: an egg's time is `obj.hatch_at` (M7)
    /// C `HATCH_EGG`.
    HatchEgg,
    /// C `FIG_TRANSFORM`: a cursed or blessed figurine comes alive.
    FigTransform,
    /// C `SHRINK_GLOB`.
    ShrinkGlob,
}

/// Cache scope disambiguates historical handles shared by saved levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectTimerTarget {
    Active(ItemId),
    Cached {
        branch: BranchId,
        depth: usize,
        item: ItemId,
    },
    /// A square of the current level (C `TIMER_LEVEL`).
    Spot(Coord),
    /// A square of a level the hero has left.
    CachedSpot {
        branch: BranchId,
        depth: usize,
        at: Coord,
    },
}

impl ObjectTimerTarget {
    /// On the current level, or with the hero.
    fn is_active(self) -> bool {
        matches!(self, Self::Active(_) | Self::Spot(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectTimer {
    pub target: ObjectTimerTarget,
    pub kind: ObjectTimerKind,
    /// Preserve the original deadline during overdue level catch-up.
    pub due: u64,
    /// Increasing identity, retained across restoration. Queue order, rather
    /// than this identity, resolves equal deadlines after C-style reinsertion.
    pub serial: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ObjectTimerQueue {
    pub(super) entries: Vec<ObjectTimer>,
    next_serial: u64,
}

impl ObjectTimerQueue {
    pub(crate) fn validate_snapshot(&self) -> Result<(), String> {
        let timers = &self.entries;
        for (index, timer) in timers.iter().enumerate() {
            if timer.serial >= self.next_serial {
                return Err("object timer serial exceeds persisted insertion counter".into());
            }
            if timers[..index].iter().any(|previous| {
                previous.serial == timer.serial
                    || (previous.target == timer.target && previous.kind == timer.kind)
            }) {
                return Err("duplicate persisted object timer".into());
            }
            if index > 0 {
                let previous = timers[index - 1];
                if previous.due > timer.due {
                    return Err("persisted object timers are out of due order".into());
                }
            }
        }
        Ok(())
    }

    /// Remove the first active due entry, preserving cached entries and tie order.
    pub(crate) fn pop_due_active(&mut self, turn: u64) -> Option<ObjectTimer> {
        let index = self
            .entries
            .iter()
            .position(|timer| timer.due <= turn && timer.target.is_active())?;
        Some(self.entries.remove(index))
    }

    pub fn entries(&self) -> &[ObjectTimer] {
        &self.entries
    }

    /// Borrowed clock operation; callers supply only object residency lookup.
    pub(crate) fn reconcile(&mut self, mut exists: impl FnMut(ObjectTimerTarget) -> bool) {
        self.entries.retain(|timer| exists(timer.target));
    }

    pub(crate) fn start_at(
        &mut self,
        target: ObjectTimerTarget,
        kind: ObjectTimerKind,
        due: Option<u64>,
        mut exists: impl FnMut(ObjectTimerTarget) -> bool,
    ) -> Result<u64, ObjectTimerError> {
        self.reconcile(&mut exists);
        self.start_at_preserving(target, kind, due, exists(target))
    }

    /// Insert with an authenticated observation of this target only. Other
    /// registrations remain untouched when their residency was not observed.
    pub(crate) fn start_at_preserving(
        &mut self,
        target: ObjectTimerTarget,
        kind: ObjectTimerKind,
        due: Option<u64>,
        target_exists: bool,
    ) -> Result<u64, ObjectTimerError> {
        if !target_exists {
            return Err(ObjectTimerError::MissingObject);
        }
        if self
            .entries
            .iter()
            .any(|t| t.target == target && t.kind == kind)
        {
            return Err(ObjectTimerError::Duplicate);
        }
        let due = due.ok_or(ObjectTimerError::ClockOverflow)?;
        let serial = self.next_serial;
        let next = serial
            .checked_add(1)
            .ok_or(ObjectTimerError::SerialOverflow)?;
        self.next_serial = next;
        self.insert(ObjectTimer {
            target,
            kind,
            due,
            serial,
        });
        Ok(serial)
    }

    pub(crate) fn cancel(&mut self, target: ObjectTimerTarget) -> usize {
        let before = self.entries.len();
        self.entries.retain(|timer| timer.target != target);
        before - self.entries.len()
    }

    /// The timers of the current level's squares go to the squares `to` tells: the level is
    /// flipped. Their order stays.
    // C: sp_lev.c flip_level, the timed effects
    pub(crate) fn move_spots(&mut self, to: impl Fn(Coord) -> Coord) {
        for timer in &mut self.entries {
            if let ObjectTimerTarget::Spot(at) = &mut timer.target {
                *at = to(*at);
            }
        }
    }

    /// Level residency: retarget active timers on items leaving the live
    /// level, and those of its squares, to cached targets keyed by the stored
    /// level.
    pub(crate) fn cache_active_targets(
        &mut self,
        branch: BranchId,
        depth: usize,
        items: &[ItemId],
    ) {
        for timer in &mut self.entries {
            match timer.target {
                ObjectTimerTarget::Active(item) if items.contains(&item) => {
                    timer.target = ObjectTimerTarget::Cached {
                        branch,
                        depth,
                        item,
                    };
                }
                ObjectTimerTarget::Spot(at) => {
                    timer.target = ObjectTimerTarget::CachedSpot { branch, depth, at };
                }
                _ => {}
            }
        }
    }

    /// Level residency: remap cached timers for a restored level back to
    /// active targets via the stored-item handle lookup. C writes in queue
    /// order and restores sequentially with insert-before equals, so local
    /// restored ties precede preexisting globals.
    pub(crate) fn restore_cached_targets(
        &mut self,
        branch: BranchId,
        depth: usize,
        lookup: impl Fn(ItemId) -> Option<ItemId>,
    ) {
        let saved = std::mem::take(&mut self.entries);
        let mut restored = Vec::new();
        for mut timer in saved {
            timer.target = match timer.target {
                ObjectTimerTarget::Cached {
                    branch: b,
                    depth: d,
                    item,
                } if (b, d) == (branch, depth) => match lookup(item) {
                    Some(new) => ObjectTimerTarget::Active(new),
                    None => continue,
                },
                ObjectTimerTarget::CachedSpot {
                    branch: b,
                    depth: d,
                    at,
                } if (b, d) == (branch, depth) => ObjectTimerTarget::Spot(at),
                _ => {
                    self.entries.push(timer);
                    continue;
                }
            };
            restored.push(timer);
        }
        for timer in restored {
            self.insert(timer);
        }
    }

    pub(super) fn insert(&mut self, timer: ObjectTimer) {
        // C insert_timer stops at >=: every insertion precedes existing ties,
        // including restored records whose serial is older than live timers.
        let index = self.entries.partition_point(|old| old.due < timer.due);
        self.entries.insert(index, timer);
    }
}
