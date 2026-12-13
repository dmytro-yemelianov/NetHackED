-- walk-doors-key: a kobold lord with a skeleton key, a gnome with a lock pick and a jackal behind a locked door;
-- only the first two can unlock it (monhaskey)
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
-----------   
|.........|   
|.........|   
|.........+###
|.........|   
|.........|   
-----------   ]] });
des.region({ region = {1,1,9,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 300; u.uhpmax = 300;
des.door("locked", 15, 5);
des.monster({ id = "kobold lord", x = 18, y = 5, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "skeleton key" }); end });
des.monster({ id = "gnome", x = 19, y = 5, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "lock pick" }); end });
des.monster({ id = "jackal", x = 19, y = 4, peaceful = 0, asleep = 0 });
