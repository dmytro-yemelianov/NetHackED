-- pet-wraith: the dog of the start is hungry; three wraith corpses lie next to it: it eats them and gains levels (dog_eat, mlevelgain, grow_up, little_to_big)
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
des.object({ id = "corpse", x = 9, y = 5, montype = "wraith" });
des.object({ id = "corpse", x = 9, y = 4, montype = "wraith" });
des.object({ id = "corpse", x = 9, y = 6, montype = "wraith" });
des.object({ id = "corpse", x = 10, y = 5, montype = "wraith" });
des.object({ id = "corpse", x = 10, y = 4, montype = "wraith" });
des.object({ id = "corpse", x = 10, y = 6, montype = "wraith" });
