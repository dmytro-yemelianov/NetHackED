-- walk-track: the hero walks along a dark corridor with three bends (east, south, east, south, east); a jackal, a hill orc
-- and a gnome lord start behind her out of sight and follow her track round the corners (can_track, gettrack, hastrack)
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
 -----                                   
 |....###########                        
 -----          #                        
                #                        
                #                        
                #                        
                ##########               
                         #               
                         #               
                         ############    ]] });
des.region({ region = {2,1,5,1}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {10,3,10,3}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.monster({ id = "jackal", x = 7, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "hill orc", x = 8, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome lord", x = 9, y = 3, peaceful = 0, asleep = 0 });
