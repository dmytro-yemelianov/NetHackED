-- items-bee-jelly: killer bees standing on lumps of royal jelly eat them and turns into a queen bee (bee_eat_jelly, grow_up, find_pmmonst)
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
des.monster({ id = "killer bee", x = 14, y = 4, peaceful = 0, asleep = 0 });
des.object({ id = "lump of royal jelly", x = 14, y = 4 });
des.monster({ id = "killer bee", x = 14, y = 6, peaceful = 0, asleep = 0 });
des.object({ id = "lump of royal jelly", x = 14, y = 6, buc = "blessed" });

