-- names-events: hero at (10,5) on a lit floor, empty pack, and five objects
-- on her square: a stack of daggers, a pair of boots, a ring, a potion and a
-- scroll, all unidentified.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.clear_inventory();
for _, w in ipairs({ "3 uncursed +0 daggers", "uncursed +0 pair of fumble boots",
                     "uncursed ring of protection", "uncursed potion of sleeping",
                     "uncursed scroll of teleportation" }) do
  obj.new(w):placeobj(u.ux, u.uy);
end
