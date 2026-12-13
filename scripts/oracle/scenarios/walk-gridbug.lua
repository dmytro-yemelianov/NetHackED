-- walk-gridbug: grid bugs and a xan in a lit room; grid bugs move only along the grid (NODIAG)
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
---------------------
|...................|
|...................|
|...................|
|...................|
|...................|
---------------------]] });
des.region({ region = {1,1,19,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 600; u.uhpmax = 600;
des.monster({ id = "grid bug", x = 16, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "grid bug", x = 18, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "grid bug", x = 20, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "xan", x = 22, y = 4, peaceful = 0, asleep = 0 });
