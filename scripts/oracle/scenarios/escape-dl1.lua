-- escape-dl1: hero at (9,5) on a lit floor; the up stairs of dungeon
-- level 1 at (10,5) are the only stairs. The script steps onto them.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.levregion({ region = {10,5,10,5}, region_islev = true, type = "branch" });
des.teleport_region({ region = {9,5,9,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do
  if v.x ~= 10 or v.y ~= 5 then des.terrain(v.x, v.y, "."); end
end
