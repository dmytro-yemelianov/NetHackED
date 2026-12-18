-- pet-away-long: a closet of four squares: the up stairs, the hero, her tame gnome and an unseen trap door. The gnome steps onto the trap door (migrate_to_level), the hero waits 700 turns and follows: mon_arrive catches the gnome up (mon_catchup_elapsed_time)
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
------
|....|
------]] });
des.region({ region = {1,1,4,1}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {7,3,7,3}, region_islev = true, dir = "both" });
-- the up stairs go to the closet's first square, so the hero's start is free (a region cannot place her on a stair)
des.stair("up", 1, 1);
des.finalize_level();
-- after finalize_level the coordinates are absolute (sp_lev.c lspo_map leaves xstart/ystart at the map's corner until then)
u.uhp = 900; u.uhpmax = 900;
des.trap({ type = "trap door", x = 9, y = 3, seen = false });
des.monster({ id = "gnome", x = 8, y = 3, peaceful = 0, asleep = 0 });
