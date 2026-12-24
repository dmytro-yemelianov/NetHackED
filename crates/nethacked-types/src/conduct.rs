//! The conducts the hero keeps (C `struct u_conduct`, you.h).

use serde::{Deserialize, Serialize};

/// C `struct u_conduct`: how often each conduct was broken, under C's names.
// not modelled: `food`, `weaphit`, `polyselfs`, `wisharti` and `sokocheat` are counted
// nowhere yet (M7)
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConductTracker {
    /// C `unvegetarian` (you.h:148: eaten any animal).
    pub unvegetarian: u32,
    /// C `unvegan` (you.h:149: any animal byproduct).
    pub unvegan: u32,
    /// C `food` (you.h:150: any comestible).
    pub food: u32,
    /// C `gnostic` (you.h:151: used prayer, priest, or altar).
    pub gnostic: u32,
    /// C `weaphit` (you.h:152: hit a monster with a weapon).
    pub weaphit: u32,
    /// C `killer` (you.h:153: killed a monster yourself).
    pub killer: u32,
    /// C `literate` (you.h:154: read something).
    pub literate: u32,
    /// C `polypiles` (you.h:155: polymorphed an object).
    pub polypiles: u32,
    /// C `polyselfs` (you.h:156: transformed yourself).
    pub polyselfs: u32,
    /// C `wishes` (you.h:157: used a wish).
    pub wishes: u32,
    /// C `wisharti` (you.h:158: wished for an artifact).
    pub wisharti: u32,
    /// C `sokocheat` (you.h:160: broke the rules of Sokoban).
    pub sokocheat: u32,
    /// C `pets` (you.h:161: obtained a pet).
    pub pets: u32,
    /// C `genocides` (C counts them from `svm.mvitals` (insight.c num_genocides)).
    pub genocides: u32,
}

impl ConductTracker {
    pub fn pacifist(&self) -> bool {
        self.killer == 0
    }

    pub fn vegan(&self) -> bool {
        self.unvegan == 0
    }

    pub fn vegetarian(&self) -> bool {
        self.unvegetarian == 0
    }

    pub fn atheist(&self) -> bool {
        self.gnostic == 0
    }

    pub fn illiterate(&self) -> bool {
        self.literate == 0
    }

    pub fn genocideless(&self) -> bool {
        self.genocides == 0
    }

    pub fn polypileless(&self) -> bool {
        self.polypiles == 0
    }

    pub fn wishless(&self) -> bool {
        self.wishes == 0
    }
}
