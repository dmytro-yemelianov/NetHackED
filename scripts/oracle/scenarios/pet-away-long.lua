-- pet-away-long: the hero goes down the stairs while her tame gnome is far away, waits 400 turns, and comes back up: the gnome stayed on the level
-- and is found again (mon_catchup_elapsed_time, losedogs)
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
des.monster({ id = "gnome", x = 22, y = 7, peaceful = 0, asleep = 0 });
