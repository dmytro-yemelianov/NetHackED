-- walk-hider: a garter snake and a snake walk over objects on the floor and hide under them; a piercer on the ceiling; the hero walks about (hideunder, can_hide_under_obj, m_move refuses to leave a hiding place)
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
u.uhp = 600; u.uhpmax = 600;
-- hiders hide only after a move onto an object (monmove.c postmov:1692), so the snakes
-- start east of rows of objects and walk over them toward the hero
for x = 13, 17 do
    des.object({ id = "dagger", x = x, y = 4 });
    des.object({ id = "tin", x = x, y = 6 });
end
des.object({ id = "apple", x = 15, y = 3 });
des.monster({ id = "garter snake", x = 22, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "snake", x = 22, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "rock piercer", x = 15, y = 3, peaceful = 0, asleep = 0 });
