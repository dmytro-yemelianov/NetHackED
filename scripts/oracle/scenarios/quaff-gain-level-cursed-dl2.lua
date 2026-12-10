-- quaff-gain-level-cursed-dl2: run once on level 1 (a bare level, so the
-- hero arrives on an empty level when she rises) and once on level 2,
-- where she gets a cursed potion of gain level.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
if u.depth == 2 then
  u.giveobj(obj.new("cursed potion of gain level"));
end
