-- walk-angry: the hero attacks a peaceful gnome with other peacefuls looking on: it gets angry and so do some of them (attack_checks, setmangry, peacefuls_respond, wakeup)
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
des.monster({ id = "gnome", x = 9, y = 5, peaceful = 1, asleep = 0 });
des.monster({ id = "gnome lord", x = 10, y = 4, peaceful = 1, asleep = 0 });
des.monster({ id = "dwarf", x = 10, y = 6, peaceful = 1, asleep = 0 });
des.monster({ id = "hobbit", x = 8, y = 3, peaceful = 1, asleep = 0 });
des.monster({ id = "gnome", x = 7, y = 6, peaceful = 1, asleep = 1 });

