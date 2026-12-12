-- discover-by-use: hero at (10,5) on a lit floor, empty pack, then (a to f)
-- two unidentified rings of protection (+2, +1), an amulet of change and
-- three potions: gain ability (blessed), restore ability and gain level
-- (uncursed).
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.clear_inventory();
for _, w in ipairs({ "uncursed +2 ring of protection", "uncursed +1 ring of protection",
                     "uncursed amulet of change",
                     "blessed potion of gain ability", "uncursed potion of restore ability",
                     "uncursed potion of gain level" }) do
  u.giveobj(obj.new(w));
end
