-- walk-phase: a xorn and a ghost-like shade? (no: a xorn and a earth elemental) in the rock east of the room walk through walls to the hero (may_passwall)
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
---------------------  ]] });
des.region({ region = {1,1,19,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.terrain(70, 18, "."); -- a floor far east: the level then reaches x=72, so the rock between is diggable and passable (bound_digging, mkmaze.c:1441)
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 600; u.uhpmax = 600;
des.monster({ id = "xorn", x = 30, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "earth elemental", x = 30, y = 6, peaceful = 0, asleep = 0 });
