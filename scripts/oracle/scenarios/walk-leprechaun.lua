-- walk-leprechaun: a leprechaun with gold shut in a dark room out of the hero's sight buries its gold (leppie_stash, mdrop_obj)
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
---------------------
|.........|.........|
|.........|.........|
|.........+.........|
|.........|.........|
|.........|.........|
---------------------]] });
des.region({ region = {1,1,9,5}, lit = 1, type = "ordinary", irregular = false });
des.region({ region = {11,1,19,5}, lit = 0, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.door("closed", 15, 5);
des.monster({ id = "leprechaun", x = 20, y = 4, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "gold piece", quantity = 300 }); end });
des.monster({ id = "leprechaun", x = 18, y = 3, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "gold piece", quantity = 40 }); end });
des.monster({ id = "leprechaun", x = 19, y = 6, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "gold piece", quantity = 60 }); end });
des.monster({ id = "leprechaun", x = 22, y = 6, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "gold piece", quantity = 80 }); end });

