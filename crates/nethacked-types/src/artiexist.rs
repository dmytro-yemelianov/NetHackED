//! Which artifacts are in the game and how they came (C `artiexist[]`) and
//! which the hero has discovered (C `artidisco[]`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// C `ONAME_VIA_NAMING`: made by naming an item.
// C: hack.h
pub const ONAME_VIA_NAMING: u32 = 0x0002;
/// C `ONAME_WISH`: made by a wish.
// C: hack.h
pub const ONAME_WISH: u32 = 0x0004;
/// C `ONAME_GIFT`: a divine reward.
// C: hack.h
pub const ONAME_GIFT: u32 = 0x0008;
/// C `ONAME_VIA_DIP`: Excalibur made in a fountain.
// C: hack.h
pub const ONAME_VIA_DIP: u32 = 0x0010;
/// C `ONAME_LEVEL_DEF`: placed by a special level's definition.
// C: hack.h
pub const ONAME_LEVEL_DEF: u32 = 0x0020;
/// C `ONAME_BONES`: came from a bones file.
// C: hack.h
pub const ONAME_BONES: u32 = 0x0040;
/// C `ONAME_RANDOM`: made at random, the default origin.
// C: hack.h
pub const ONAME_RANDOM: u32 = 0x0080;
/// C `ONAME_KNOW_ARTI`: she knows that it is in the game.
// C: hack.h
pub const ONAME_KNOW_ARTI: u32 = 0x0100;

/// C `struct arti_info` (artifact.h).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArtiInfo {
    pub exists: bool,
    pub found: bool,
    pub gift: bool,
    pub wish: bool,
    pub named: bool,
    pub viadip: bool,
    pub lvldef: bool,
    pub bones: bool,
    pub rndm: bool,
}

/// C `artiexist[]` by artifact id, and `artidisco[]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArtiExist {
    info: BTreeMap<String, ArtiInfo>,
    /// The discovered artifacts, in the order she discovered them.
    disco: Vec<String>,
}

impl ArtiExist {
    /// C `artiexist[m].exists`.
    pub fn contains(&self, art: &str) -> bool {
        self.info.get(art).is_some_and(|i| i.exists)
    }

    pub fn info(&self, art: &str) -> ArtiInfo {
        self.info.get(art).copied().unwrap_or_default()
    }

    /// C `nartifact_exist()`.
    // C: artifact.c nartifact_exist
    pub fn len(&self) -> usize {
        self.info.values().filter(|i| i.exists).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The artifact is in the game; what is known of how it came stays.
    pub fn insert(&mut self, art: impl Into<String>) {
        self.info.entry(art.into()).or_default().exists = true;
    }

    /// C `artifact_exists(..., FALSE)`: un-created, to be made again later.
    // C: artifact.c artifact_exists
    pub fn remove(&mut self, art: &str) {
        self.info.remove(art);
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// C `artifact_origin`: the artifact exists, and came as `flags` tell.
    // C: artifact.c artifact_origin
    pub fn origin(&mut self, art: &str, flags: u32) {
        let has = |bit| flags & bit != 0;
        let info = ArtiInfo {
            exists: true,
            found: has(ONAME_KNOW_ARTI),
            gift: has(ONAME_GIFT),
            wish: has(ONAME_WISH),
            named: has(ONAME_VIA_NAMING),
            viadip: has(ONAME_VIA_DIP),
            lvldef: has(ONAME_LEVEL_DEF),
            bones: has(ONAME_BONES),
            rndm: has(ONAME_RANDOM),
        };
        self.info.insert(art.to_string(), info);
    }

    /// C `artiexist[a].found = 1`: she has come by it, or seen it named.
    // C: artifact.c found_artifact
    pub fn found(&mut self, art: &str) {
        self.info.entry(art.to_string()).or_default().found = true;
    }

    /// C `discover_artifact(m)`: listed once, in the order discovered.
    // C: artifact.c discover_artifact
    pub fn discover(&mut self, art: &str) {
        if !self.disco.iter().any(|a| a == art) {
            self.disco.push(art.to_string());
        }
    }

    pub fn discovered(&self) -> &[String] {
        &self.disco
    }
}
