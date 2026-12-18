-- items-wield-giant: a hill giant and a stone giant, each with a club, a quarterstaff, a boulder and a sword in the pack, and a hill orc with a scimitar and an
-- axe: which weapon each takes in hand (select_hwep, mon_wield_item)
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
des.teleport_region({ region = {24,5,24,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.monster({ id = "hill giant", x = 8, y = 4, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "club" }); des.object({ id = "quarterstaff" }); des.object({ id = "long sword" }); end });
des.monster({ id = "stone giant", x = 8, y = 6, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "two-handed sword" }); des.object({ id = "battle-axe" }); des.object({ id = "boulder" }); end });
des.monster({ id = "hill orc", x = 9, y = 5, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "scimitar" }); des.object({ id = "axe" }); end });
