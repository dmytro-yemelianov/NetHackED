-- stack-merge: hero at (10,5) on a lit floor with an empty pack and one
-- uncursed +0 dagger on each of (10,5), (11,5) and (12,5).
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.clear_inventory();
for x = 10, 12 do
  obj.new("uncursed +0 dagger"):placeobj(x, 5);
end
