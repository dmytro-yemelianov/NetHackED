-- engulf-mm: a pet jackal, a fog cloud and a pyrolisk fight under conflict: gulpmm and gazemm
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
des.monster({ id = "jackal", x = 9, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "fog cloud", x = 10, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "pyrolisk", x = 10, y = 4, peaceful = 0, asleep = 0 });
u.giveobj(obj.new("uncursed ring of conflict"));
