-- pet-stairs: a lit room of 10 by 5 (x 6 to 15, y 3 to 7) with a down
-- staircase at (14,5) (map coordinates 9,3); the hero stands on it with the little dog of the
-- start next to her. She goes down at once: the new level
-- is C's own (mklev), the dog follows (keepdogs, losedogs, mon_arrive).
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
------------
|..........|
|..........|
|..........|
|..........|
|..........|
------------]] });
des.region({ region = {1,1,10,5}, lit = 1, type = "ordinary", irregular = false });
des.stair("down", 9, 3);
des.teleport_region({ region = {13,5,13,5}, region_islev = true, dir = "both" });
des.finalize_level();
u.uhp = 300; u.uhpmax = 300;
