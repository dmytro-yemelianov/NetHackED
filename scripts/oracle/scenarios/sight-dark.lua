-- sight-dark: a dark room of 12 by 5 with a doorway on each side and corridors
-- that bend (the corridor squares are unlit too).
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
--------------   
|............|   
|............|   
|............|   
|............|   
|............|   
-------+------   
       #         
   #####         
   #             
   ###########   
             #   
             ####]] });
des.region({ region = {1,1,12,5}, lit = 0, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
des.door("open", 12, 8);
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
