-- walk-dig-welded: dwarves that want to dig in solid rock with a weapon welded to the hand (a cursed axe), with a battle-axe and a shield, and a plain one with only an axe
-- (m_digweapon_check, mon_wield_item NEED_PICK_OR_AXE, NEED_AXE)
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
u.uhp = 900; u.uhpmax = 900;
for x = 26, 30 do for y = 3, 7 do des.terrain(x, y, "-"); end end
for y = 4, 6 do des.terrain(28, y, "."); end
des.monster({ id = "dwarf", x = 28, y = 4, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "axe", buc = "cursed" }); des.object({ id = "pick-axe" }); end });
des.monster({ id = "dwarf lord", x = 28, y = 5, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "battle-axe" }); des.object({ id = "dwarvish roundshield" }); des.object({ id = "pick-axe" }); end });
des.monster({ id = "dwarf", x = 28, y = 6, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "axe" }); end });
