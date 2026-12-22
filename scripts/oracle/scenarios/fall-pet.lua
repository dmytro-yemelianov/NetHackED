-- fall-pet: the hero falls down a hole with her dog beside her
if u.depth == 2 then
  -- fall-pet: the destination, level 2
  nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
  des.reset_level();
  des.level_flags("noflip");
  des.level_init({ style = "solidfill", fg = ".", lit = true });
  des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
  des.finalize_level();
  for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
else
  -- fall-pet: the hero falls down a hole with her dog beside her
  nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
  des.reset_level();
  des.level_flags("noflip");
  des.level_init({ style = "solidfill", fg = ".", lit = true });
  des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
  des.terrain(70,18,".");des.levregion({ region = {70,18,70,18}, region_islev = true, type = "branch" });
  des.finalize_level();
  for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
  u.uhpmax = 900; u.uhp = 900;
  des.trap({ type = "hole", x = 11, y = 5, victim = false });
end
