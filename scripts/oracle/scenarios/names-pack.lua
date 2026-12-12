-- names-pack: hero at (10,5) on a lit floor with an empty pack and about 30
-- objects staged by wish text (readobjnam), most of them unidentified.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.clear_inventory();
local wishes = {
  "dagger", "2 uncursed daggers", "3 blessed +2 darts", "cursed rusty -1 dwarvish iron helm",
  "blessed +1 long sword", "pair of boots", "uncursed +0 cloak of protection",
  "ring of protection", "2 rings of free action", "blessed amulet of life saving",
  "potion of healing", "3 potions of water", "uncursed potion of sleeping", "2 scrolls of identify",
  "cursed scroll of teleportation", "spellbook of force bolt", "wand of striking",
  "blessed wand of digging", "3 food rations", "tin of spinach", "egg", "kobold corpse",
  "lit oil lamp", "2 wax candles", "magic marker", "bag of holding", "sack", "figurine of a jackal",
  "statue of a gnome", "ruby", "worthless piece of blue glass", "gray stone", "leash", "towel",
  "fortune cookie", "cream pie", "boulder",
};
for _, w in ipairs(wishes) do u.giveobj(obj.new(w)); end
