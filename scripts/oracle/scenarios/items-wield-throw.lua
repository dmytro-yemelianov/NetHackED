-- items-wield-throw: a hill orc with five daggers, an Uruk-hai with a bow and arrows, an elf with an elven bow, arrows and a dagger and a hobbit with a sling:
-- they take a ranged weapon when lined up (select_rwep, monmightthrowwep, autoreturn_weapon), then fight with melee when close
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
des.teleport_region({ region = {22,5,22,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.monster({ id = "hill orc", x = 8, y = 5, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "dagger" }); des.object({ id = "dagger" }); des.object({ id = "dagger" }); des.object({ id = "dagger" }); des.object({ id = "dagger" }); end });
des.monster({ id = "Uruk-hai", x = 8, y = 3, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "orcish bow" }); des.object({ id = "orcish arrow" }); des.object({ id = "orcish arrow" }); des.object({ id = "orcish arrow" }); end });
des.monster({ id = "Woodland-elf", x = 8, y = 7, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "elven bow" }); des.object({ id = "elven arrow" }); des.object({ id = "elven arrow" }); des.object({ id = "elven dagger" }); end });
des.monster({ id = "hobbit", x = 9, y = 4, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "sling" }); des.object({ id = "flint" }); des.object({ id = "flint" }); end });
