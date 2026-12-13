-- walk-mimic: the hero walks into two mimics that pretend to be boulders and strikes them (stumble_onto_mimic, that_is_a_mimic, seemimic)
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
des.monster({ id = "small mimic", x = 9, y = 5, peaceful = 0, asleep = 1, appear_as = "obj:boulder" });
des.monster({ id = "large mimic", x = 12, y = 3, peaceful = 0, asleep = 0, appear_as = "obj:boulder" });

