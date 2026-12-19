-- muse-stone: under conflict a chickatrice touches a gnome lord who carries a lizard corpse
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
des.monster({ id = "gnome lord", x = 9, y = 5, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "corpse", montype = "lizard" }); end });
des.monster({ id = "chickatrice", x = 10, y = 5, peaceful = 0, asleep = 0 });
u.giveobj(obj.new("uncursed ring of conflict"));
