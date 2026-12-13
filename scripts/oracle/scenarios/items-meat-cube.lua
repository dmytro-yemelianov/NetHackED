-- items-meat-cube: a gelatinous cube moves over organic and other objects and eats the organic ones (meatobj, meatbox: a chest with things in it),
-- engulfing the rest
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
des.teleport_region({ region = {24,5,24,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.object({ id = "food ration", x = 10, y = 5 });
des.object({ id = "apple", x = 11, y = 5 });
des.object({ id = "dagger", x = 12, y = 5 });
des.object({ id = "leather armor", x = 13, y = 5 });
des.object({ id = "large box", x = 14, y = 5, contents = function() des.object({ id = "dagger" }); des.object({ id = "apple" }); des.object({ id = "scroll of identify" }); end });
des.object({ id = "corpse", montype = "troll", x = 20, y = 4 });
des.object({ id = "chest", x = 21, y = 5, contents = function() des.object({ id = "food ration" }); des.object({ id = "tin" }); end });
des.object({ id = "scroll of identify", x = 15, y = 5 });
des.object({ id = "cloak of protection", x = 16, y = 5 });
des.object({ id = "potion of water", x = 17, y = 5 });
des.object({ id = "corpse", x = 18, y = 5, montype = "lizard" });
des.object({ id = "corpse", x = 19, y = 5, montype = "wraith" });
des.monster({ id = "gelatinous cube", x = 8, y = 5, peaceful = 0, asleep = 0 });
