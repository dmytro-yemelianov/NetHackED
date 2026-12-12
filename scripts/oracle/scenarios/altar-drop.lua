-- altar-drop: hero at (10,5) on a neutral altar on a lit floor, empty pack,
-- then (a to f) objects of known types: a blessed dagger, 3 cursed arrows, an
-- uncursed spear, 2 blessed crossbow bolts, a cursed dented pot and a
-- blindfold; gold.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
-- after the stairs are gone: one of them was under her
des.altar({ x = 10, y = 5, align = "neutral", type = "altar" });
u.clear_inventory();
for _, w in ipairs({ "blessed +0 dagger", "3 cursed +0 arrows",
                     "uncursed +0 spear", "2 blessed +1 crossbow bolts",
                     "cursed +0 dented pot", "uncursed blindfold",
                     "7 gold pieces" }) do
  u.giveobj(obj.new(w));
end
