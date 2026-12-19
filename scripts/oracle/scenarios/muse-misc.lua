-- muse-misc: monsters drink gain level and invisibility, open a bag, and a dwarf with a bullwhip faces the wielding hero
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
des.monster({ id = "gnome", x = 11, y = 3, peaceful = 0, asleep = 0, inventory = function() des.object({ class = "!", id = "gain level" }); end });
des.monster({ id = "gnome lord", x = 11, y = 4, peaceful = 0, asleep = 0, inventory = function() des.object({ class = "!", id = "invisibility" }); end });
des.monster({ id = "gnomish wizard", x = 11, y = 6, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "bag of holding", contents = function() des.object("dagger"); end }); end });
des.monster({ id = "dwarf", x = 9, y = 5, peaceful = 0, asleep = 0, inventory = function() des.object("bullwhip"); end });
