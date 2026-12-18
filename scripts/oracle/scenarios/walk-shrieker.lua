-- walk-shrieker: a shrieker next to the hero (m_respond acts only within one square) shrieks while the hero waits; the shriek wakes sleepers (m_respond, m_respond_shrieker, aggravate, wake_nearto)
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
u.uhp = 900; u.uhpmax = 900;
des.monster({ id = "shrieker", x = 9, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "jackal", x = 18, y = 6, peaceful = 0, asleep = 1 });
des.monster({ id = "gnome", x = 17, y = 3, peaceful = 0, asleep = 1 });

