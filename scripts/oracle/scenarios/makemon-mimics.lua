-- makemon-mimics: 60 small, 60 large and 60 giant mimics made one at a time at random places of a level with a door, a fountain, an altar, a throne and stairs
-- (makemon, set_mimic_sym: what each one pretends to be)
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
-----------------------------+  
|.....|.......................| 
|.....|....{.........._........|
|.....+...........\...........| 
|.....|......................>| 
|.....|......................<| 
|.....|.......................|  
|.....|.......................|  
|.....|.......................|  
|.....|.......................|  
|.....|.......................|  
|.....|.......................|  
|.....|.......................|  
|.....|.......................|  
|.....|.......................|  
|.....|.......................|  
------------------------------- ]] });
des.region({ region = {1,1,29,15}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.stair("down", 28, 4);
des.stair("up", 28, 5);
des.door("closed", 34, 5);
des.finalize_level();
u.uhp = 300; u.uhpmax = 300;
des.object({ id = "dagger", x = 10, y = 3 });
des.object({ id = "dagger", x = 10, y = 3 });
des.object({ id = "apple", x = 12, y = 4 });
des.object({ id = "gold piece", x = 14, y = 5 });
des.object({ id = "boulder", x = 16, y = 3 });
