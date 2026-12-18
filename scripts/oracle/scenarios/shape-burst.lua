-- shape-burst: chameleons and a doppelganger in armor of many kinds change shape for 300 turns: forms too big for it burst the armor, small ones let it fall (newcham, mon_break_armor, break_armor)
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
u.uhp = 4000; u.uhpmax = 4000;
des.monster({ id = "chameleon", x = 12, y = 3, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "plate mail" }); des.object({ id = "dwarvish iron helm" }); des.object({ id = "cloak of protection" }); end });
des.monster({ id = "chameleon", x = 12, y = 4, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "elven mithril-coat" }); des.object({ id = "T-shirt" }); des.object({ id = "orcish cloak" }); des.object({ id = "small shield" }); end });
des.monster({ id = "chameleon", x = 12, y = 6, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "leather armor" }); des.object({ id = "high boots" }); des.object({ id = "leather gloves" }); des.object({ id = "orcish helm" }); end });
des.monster({ id = "chameleon", x = 14, y = 5, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "mummy wrapping" }); des.object({ id = "dwarvish roundshield" }); des.object({ id = "iron shoes" }); end });
des.monster({ id = "doppelganger", x = 14, y = 4, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "crystal plate mail" }); des.object({ id = "gauntlets of power" }); des.object({ id = "elven cloak" }); end });

