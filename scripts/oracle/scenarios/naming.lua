-- naming: hero at (10,5) on a lit floor, empty pack, then (a to g) a stack,
-- a weapon, a novel, an imitation of the Amulet, a ring, a second potion and
-- gold. Two darts lie under her, a wand next to her, a ring five squares east.
-- des.object counts its columns from 0.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.object({ id = "dart", x = 9, y = 5, quantity = 2, buc = "uncursed", spe = 0 });
des.object({ id = "adornment", class = "=", x = 14, y = 5, buc = "uncursed", spe = 1 });
des.object({ id = "sleep", class = "/", x = 10, y = 5, buc = "uncursed", spe = 3 });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.clear_inventory();
for _, w in ipairs({ "3 uncursed potions of booze", "uncursed +0 dagger",
                     "uncursed novel",
                     "uncursed cheap plastic imitation of the Amulet of Yendor",
                     "uncursed +1 ring of protection",
                     "uncursed potion of healing", "7 gold pieces" }) do
  u.giveobj(obj.new(w));
end
