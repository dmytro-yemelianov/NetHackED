-- items-wield-silver: an imp and a vampire lord (they hate silver) with a silver saber and a long sword; a dwarf with a mattock, a dwarvish roundshield and an axe
-- (two-handed with a shield), and an orc with a cursed scimitar that welds and a dagger (select_hwep, mon_wield_item, setmnotwielded)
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
des.monster({ id = "imp", x = 8, y = 4, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "silver saber" }); des.object({ id = "dagger" }); end });
des.monster({ id = "vampire lord", x = 8, y = 6, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "silver saber" }); des.object({ id = "long sword" }); end });
des.monster({ id = "dwarf", x = 9, y = 3, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "dwarvish mattock" }); des.object({ id = "dwarvish roundshield" }); des.object({ id = "axe" }); end });
des.monster({ id = "hill orc", x = 9, y = 7, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "scimitar", buc = "cursed" }); des.object({ id = "dagger" }); end });
