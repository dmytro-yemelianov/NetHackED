-- walk-doors-stuff: a fog cloud with gold, a brown pudding with a long sword, an ochre jelly empty-handed and a vampire at a closed door: what an amorphous monster carries can
-- keep it from flowing under the door (can_ooze, can_fog, stuff_prevents_passage), a vampire turns into a fog cloud to pass (vamp_shift)
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
-----------   
|.........|   
|.........|   
|.........+###
|.........|   
|.........|   
-----------   ]] });
des.region({ region = {1,1,9,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.door("closed", 15, 5);
des.monster({ id = "fog cloud", x = 18, y = 5, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "gold piece" }); end });
des.monster({ id = "brown pudding", x = 19, y = 5, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "long sword" }); end });
des.monster({ id = "ochre jelly", x = 19, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "vampire", x = 18, y = 4, peaceful = 0, asleep = 0 });
