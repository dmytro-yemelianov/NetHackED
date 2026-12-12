-- identify-scroll: hero at (10,5) on a lit floor, empty pack, then seven
-- unidentified objects (a to g: a ring of free action, a wand of striking, an
-- amulet of ESP, a potion of healing, a scroll of teleportation, 3 daggers
-- and a spellbook of force bolt) and three unidentified scrolls of identify:
-- blessed (h), uncursed (i) and cursed (j).
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.clear_inventory();
for _, w in ipairs({ "uncursed ring of free action", "uncursed wand of striking",
                     "uncursed amulet of ESP", "uncursed potion of healing",
                     "uncursed scroll of teleportation", "3 uncursed +2 daggers",
                     "uncursed spellbook of force bolt",
                     "blessed scroll of identify", "uncursed scroll of identify",
                     "cursed scroll of identify" }) do
  u.giveobj(obj.new(w));
end
