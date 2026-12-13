-- walk-dig-pick: a dwarf with a pick-axe and one with a mattock in solid rock east of the room; they dig toward the hero
-- (mdig_tunnel, m_digweapon_check, may_dig)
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
u.uhp = 300; u.uhpmax = 300;
des.monster({ id = "dwarf", x = 28, y = 4, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "pick-axe" }); end });
des.monster({ id = "dwarf", x = 28, y = 6, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "dwarvish mattock" }); end });
for x = 26, 30 do for y = 3, 7 do des.terrain(x, y, "-"); end end
for y = 4, 6 do des.terrain(28, y, "."); end
