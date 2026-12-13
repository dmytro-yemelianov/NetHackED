-- pet-nowhere: a closet of three squares: the hero jumps into a hole with her dog, climbs back by the stairs where a sleeping gnome stands, and the dog follows: no room for it (u_collide_m, mnexto, deal_with_overcrowding, mon_arrive, losedogs, failed arrivals)
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
-----
|...|
-----]] });
des.region({ region = {1,1,3,1}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {7,3,7,3}, region_islev = true, dir = "both" });
des.stair("down", 8, 3);
des.finalize_level();
u.uhp = 900; u.uhpmax = 900;
des.trap({ type = "hole", x = 7, y = 3, seen = true });
des.monster({ id = "gnome", x = 8, y = 3, peaceful = 0, asleep = 1 });

