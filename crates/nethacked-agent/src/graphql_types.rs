//! The declarative catalog rows of the GraphQL schema (roles, races, the
//! bestiary, the item catalog).

use async_graphql::SimpleObject;

#[derive(SimpleObject)]
pub struct RoleEntryGql {
    pub id: String,
    pub name: String,
    pub base_hp: u32,
    pub ac: i32,
    pub speed: u32,
    pub default_alignment: String,
    pub starting_items: Vec<String>,
}

#[derive(SimpleObject)]
pub struct RaceEntryGql {
    pub id: String,
    pub name: String,
}

#[derive(SimpleObject)]
pub struct BestiaryEntryGql {
    pub name: String,
    pub glyph: String,
    pub base_hp: u32,
    pub ac: i32,
    pub speed: u32,
    pub level: u32,
}

#[derive(SimpleObject)]
pub struct ItemEntryGql {
    pub name: String,
    pub class: String,
    pub weight: u32,
    pub cost: u32,
    pub is_container: bool,
    pub is_bag_of_holding: bool,
}
