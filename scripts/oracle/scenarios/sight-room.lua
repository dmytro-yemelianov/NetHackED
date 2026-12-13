-- sight-room: a lit room of 18 by 7 with a pillar (two wall squares) and two
-- doors in its south wall, one open and one closed.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
--------------------
|..................|
|..................|
|......|...........|
|......|...........|
|..................|
|..................|
|..................|
--------------------]] });
des.region({ region = {1,1,18,7}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {7,4,7,4}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
des.door("open", 10, 10);
des.door("closed", 17, 10);
