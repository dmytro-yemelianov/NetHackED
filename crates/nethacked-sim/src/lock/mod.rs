//! Locks (lock.c), card L1: the state of the picking ([`context`]), the key
//! applied ([`pick`]), the work on the lock ([`work`]), `#force` ([`force`])
//! and the doors that the hero opens and shuts by hand ([`door`]).

mod context;
mod door;
mod force;
mod magic;
mod pick;
mod work;

/// C's `PICKLOCK_LEARNED_SOMETHING`, `PICKLOCK_DID_NOTHING` and
/// `PICKLOCK_DID_SOMETHING`: only the second takes no time.
const LEARNED_SOMETHING: i32 = -1;
const DID_NOTHING: i32 = 0;
const DID_SOMETHING: i32 = 1;
