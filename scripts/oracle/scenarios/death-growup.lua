-- death-growup: the little dog of the start and twelve newts: each kill is
-- a chance to grow up (grow_up); the dog gets more hit points and may become
-- a dog.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
-------------------
|.................|
|.................|
|.................|
|.................|
|.................|
-------------------]] });
des.region({ region = {1,1,17,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 300; u.uhpmax = 300;
for i = 0, 5 do
  des.monster({ id = "newt", x = 11, y = 3 + (i % 5), peaceful = 0, asleep = 0 });
  des.monster({ id = "newt", x = 12, y = 3 + (i % 5), peaceful = 0, asleep = 0 });
end
