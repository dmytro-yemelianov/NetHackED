-- walk-peaceful: peaceful monsters (a gnome, a dwarf, a hobbit, a homunculus, a watchman-free gnome lord) wander in a room with the hero;
-- they do not approach her (appr 0), and one stands on the other's way (displacement of peacefuls)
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
u.uhp = 300; u.uhpmax = 300;
des.monster({ id = "gnome", x = 12, y = 4, peaceful = 1, asleep = 0 });
des.monster({ id = "dwarf", x = 14, y = 5, peaceful = 1, asleep = 0 });
des.monster({ id = "hobbit", x = 16, y = 3, peaceful = 1, asleep = 0 });
des.monster({ id = "gnome lord", x = 18, y = 6, peaceful = 1, asleep = 0 });
des.monster({ id = "dwarf lord", x = 20, y = 4, peaceful = 1, asleep = 0 });
