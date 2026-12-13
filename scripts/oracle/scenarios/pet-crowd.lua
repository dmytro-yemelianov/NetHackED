-- pet-crowd: the hero steps on a staircase down with the little dog, three tame monsters (a gnome, a hill orc, a kobold) and a hostile jackal next to it, and goes down:
-- who follows (keepdogs, losedogs, mon_arrive, mnexto)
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
des.teleport_region({ region = {13,5,13,5}, region_islev = true, dir = "both" });
des.stair("down", 9, 3);
des.finalize_level();
u.uhp = 900; u.uhpmax = 900;
des.monster({ id = "gnome", x = 13, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "hill orc", x = 15, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "kobold", x = 15, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "jackal", x = 14, y = 4, peaceful = 0, asleep = 0 });
