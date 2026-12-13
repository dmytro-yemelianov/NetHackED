-- walk-ranged: an Uruk-hai with a bow and arrows and a hobbit with a sling and flint stones keep their distance (m_balks_at_approaching,
-- preferredrange); a hill orc with daggers lines up (m_lined_up, lined_up, linedup)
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
des.monster({ id = "Uruk-hai", x = 22, y = 5, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "orcish bow" }); des.object({ id = "orcish arrow", quantity = 12 }); end });
des.monster({ id = "hobbit", x = 20, y = 3, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "sling" }); des.object({ id = "flint", quantity = 8 }); end });
des.monster({ id = "hill orc", x = 22, y = 7, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "dagger", quantity = 5 }); end });
