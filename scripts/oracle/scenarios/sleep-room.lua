-- sleep-room: a lit room (x 6 to 22, y 3 to 7); the hero stands at (8,5).
-- Sleepers: a jackal, a gnome and a hill orc asleep (the first two close, the
-- orc at the far end); waiters: a dwarf and a soldier ant that wait until the
-- hero comes near (STRAT_WAITFORU); a watchman-like peaceful gnome lord.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
-------------------
|.................|
|.................|
|.................|
|.................|
|.................|
-------------------]] });
des.region({ region = {1,1,17,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 300; u.uhpmax = 300;
des.monster({ id = "jackal", x = 11, y = 4, peaceful = 0, asleep = 1 });
des.monster({ id = "gnome", x = 11, y = 6, peaceful = 0, asleep = 1 });
des.monster({ id = "hill orc", x = 22, y = 5, peaceful = 0, asleep = 1 });
des.monster({ id = "dwarf", x = 16, y = 4, peaceful = 0, asleep = 0, waiting = 1 });
des.monster({ id = "soldier ant", x = 16, y = 6, peaceful = 0, asleep = 0, waiting = 1 });
des.monster({ id = "gnome lord", x = 19, y = 3, peaceful = 1, asleep = 1 });
