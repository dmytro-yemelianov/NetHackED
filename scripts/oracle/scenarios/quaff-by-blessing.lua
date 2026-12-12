-- quaff-by-blessing: hero at (10,5) on a lit floor, alone, with an unknown
-- pack (a to c): two blessed potions of monster detection, a blessed potion of
-- object detection and a cursed potion of levitation.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.clear_inventory();
for _, w in ipairs({ "2 blessed potions of monster detection",
                     "blessed potion of object detection",
                     "cursed potion of levitation" }) do
  u.giveobj(obj.new(w));
end
