-- trap-magic-portal-hero: a portal to level 2
if u.depth == 2 then
  -- trap-magic-portal-hero: the destination
  nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
  des.reset_level();
  des.level_flags("noflip");
  des.level_init({ style = "solidfill", fg = ".", lit = true });
  des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
  des.levregion({ region = {12,7,12,7}, region_islev = true, type = "portal", name = "1" });
  des.finalize_level();
  for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
  u.uhpmax = 900; u.uhp = 900;
else
  -- trap-magic-portal-hero: portal
  nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
  des.reset_level();
  des.level_flags("noflip");
  des.level_init({ style = "solidfill", fg = ".", lit = true });
  des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
  des.levregion({ region = {11,5,11,5}, region_islev = true, type = "portal", name = "2" });
  des.levregion({ region = {70,18,70,18}, region_islev = true, type = "branch" });
  des.terrain(70,18,".");
  des.finalize_level();
  for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
  u.uhpmax = 900; u.uhp = 900;
end
