-- walk-pudding: the hero hits a brown pudding and a black pudding with an iron long sword: they divide (clone_mon, split_mon)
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
u.uhp = 1200; u.uhpmax = 1200;
des.monster({ id = "brown pudding", x = 9, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "black pudding", x = 9, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "green slime", x = 9, y = 6, peaceful = 0, asleep = 0 });
