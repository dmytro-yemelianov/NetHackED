-- walk-hidden: a snake walks onto a row of objects and hides under one while the hero waits; she walks into it (attack_checks, hideunder, postmov)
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
u.uhp = 900; u.uhpmax = 900;
for x = 11, 13 do des.object({ id = "dagger", x = x, y = 4 }); end
des.monster({ id = "snake", x = 18, y = 4, peaceful = 0, asleep = 0 });

