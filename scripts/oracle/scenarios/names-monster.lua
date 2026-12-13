-- names-monster: the hero names monsters with `C`: a jackal (and again, and with an empty name), a second jackal with its own kind's name, the Oracle with its name, oneself, an empty square (do_mgivenname, alreadynamed, christen_monst, new_mgivenname, free_mgivenname)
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
des.monster({ id = "jackal", x = 9, y = 5, peaceful = 0, asleep = 1 });
des.monster({ id = "jackal", x = 10, y = 5, peaceful = 0, asleep = 1 });
des.monster({ id = "Oracle", x = 11, y = 5, peaceful = 1, asleep = 1 });

