-- walk-room: the hero stands in a lit room of 11 by 5 with a door in its
-- south wall; three hostile monsters (a jackal, a goblin, a newt) are awake
-- in the room. Random generation is off by the level flag (mongen stays on,
-- so makemon works), the level has real walls and a real room.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = true });
des.map({ x = 5, y = 2, map = [[
-------------
|...........|
|...........|
|...........|
|...........|
|...........|
------+------]] });
des.region({ region = {6,3,16,7}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
des.monster({ id = "jackal", x = 14, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "goblin", x = 14, y = 7, peaceful = 0, asleep = 0 });
des.monster({ id = "newt", x = 10, y = 3, peaceful = 0, asleep = 0 });
u.uhp = 80; u.uhpmax = 80;
