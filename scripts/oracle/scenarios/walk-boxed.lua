-- walk-boxed: a jackal and a newt each shut in a one-square closet beside the lit room where the
-- hero waits, a gnome lord and a hill orc in the room; the closets have no exit, so m_move finds no square
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
---------------------  
|...................|--
|...................|.|
|...................|--
|...................|.|
|...................|--
---------------------  ]] });
des.region({ region = {1,1,19,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 300; u.uhpmax = 300;
des.monster({ id = "jackal", x = 26, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "newt", x = 26, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome lord", x = 22, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "hill orc", x = 22, y = 7, peaceful = 0, asleep = 0 });
