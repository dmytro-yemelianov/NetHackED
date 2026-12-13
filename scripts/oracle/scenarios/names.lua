-- names: a lit room (x 6 to 20, y 3 to 9) where the hero stands at (8,5),
-- and a second room behind a wall (x 24 to 30) she cannot see into. The C
-- driver stages the monsters (the `table names` item).
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
-----------------------------
|...............|...........|
|...............|...........|
|...............|...........|
|...............|...........|
|...............|...........|
|...............|...........|
|...............|...........|
-----------------------------]] });
des.region({ region = {1,1,15,7}, lit = 1, type = "ordinary", irregular = false });
des.region({ region = {17,1,27,7}, lit = 0, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
