-- walk-doors-under: a black and a brown pudding and a fog cloud in the corridor behind a closed door; amorphous ones flow under it (can_fog, can_ooze)
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
-----------       
|.........|       
|.........|       
|.........+#######
|.........|       
|.........|       
-----------       ]] });
des.region({ region = {1,1,9,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 300; u.uhpmax = 300;
des.door("closed", 15, 5);
des.monster({ id = "black pudding", x = 17, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "brown pudding", x = 18, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "fog cloud", x = 19, y = 5, peaceful = 0, asleep = 0 });
