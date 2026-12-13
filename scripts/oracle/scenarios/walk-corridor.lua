-- walk-corridor: the hero stands in a small lit room whose east door opens on
-- an unlit corridor that bends twice; three hostile monsters (a jackal, a
-- giant rat, a hill orc) come along it. Random generation is off by the level
-- flag.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
-------          
|.....|          
|.....+######### 
|.....|        # 
-------        # 
       ##########
       #         
       ####      ]] });
des.region({ region = {1,1,5,3}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {7,5,7,5}, region_islev = true, dir = "both" });
des.finalize_level();
des.door("open", 11, 4);
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 80; u.uhpmax = 80;
des.monster({ id = "jackal", x = 20, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "giant rat", x = 20, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "hill orc", x = 21, y = 7, peaceful = 0, asleep = 0 });
