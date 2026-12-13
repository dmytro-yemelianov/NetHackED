-- pet-apart: a tame jackal and a tame gnome in a second room, behind two doors and a corridor, out of the hero's sight and with no track to follow: they look for a door
-- to reach her (dog_goal, wantdoor, do_clear_area, gettrack)
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
----------      ----------
|........|      |........|
|........|      |........|
|........+######+........|
|........|      |........|
|........|      |........|
----------      ----------]] });
des.region({ region = {1,1,8,5}, lit = 1, type = "ordinary", irregular = false });
des.region({ region = {17,1,24,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.door("open", 14, 5);
des.door("open", 21, 5);
des.monster({ id = "jackal", x = 25, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome", x = 26, y = 6, peaceful = 0, asleep = 0 });
