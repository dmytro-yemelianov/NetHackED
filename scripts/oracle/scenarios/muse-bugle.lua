-- muse-bugle: a hurt soldier with a bugle blows it next to sleeping soldiers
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
u.uhp = 2000; u.uhpmax = 2000;
des.monster({ id = "soldier", x = 11, y = 5, peaceful = 0, asleep = 0, inventory = function() des.object("bugle"); end });
des.monster({ id = "soldier", x = 13, y = 4, peaceful = 0, asleep = 1 });
des.monster({ id = "soldier", x = 13, y = 5, peaceful = 0, asleep = 1 });
des.monster({ id = "soldier", x = 13, y = 6, peaceful = 0, asleep = 1 });
