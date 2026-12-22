-- run-fork: run-rooms without the newt and without random monsters (debug mongen off,
-- which the engine holds; the level's nomongen it does not), so that a G-run reaches the
-- fork, the dead end of its branch and room B (GR14-30). Two lit rooms joined by a
-- corridor with a fork. Map origin (2,2), so absolute = relative + 2. Room A is x 3-9, y 3-7
-- with its east door at (10,5); the corridor runs east from (11,5) to the door of
-- room B at (35,5), and forks at (30,5): a branch runs south from (30,6) to (30,11),
-- a dead end. Room B is x 36-42, y 3-7. The hero starts in room A at (4,5); gold,
-- a dagger lie on the way; the branch stairs are in room B at (42,7).
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = true });
des.map({ x = 2, y = 2, map = [[
---------                        ---------
|.......|                        |.......|
|.......|                        |.......|
|.......+########################+.......|
|.......|                   #    |.......|
|.......|                   #    |.......|
---------                   #    ---------
                            #             
                            #             
                            #             
]] });
des.levregion({ region = {42,7,42,7}, region_islev = true, type = "branch" });
des.teleport_region({ region = {4,5,4,5}, region_islev = true, dir = "both" });
des.region({ region = {1,1,7,5}, lit = 1, type = "ordinary", irregular = false });
des.region({ region = {34,1,40,5}, lit = 1, type = "ordinary", irregular = false });
des.door("open", 8, 3);
des.door("broken", 33, 3);
des.object({ id = "dagger", x = 6, y = 2 });
des.object({ class = "$", x = 20, y = 3, quantity = 20 });
des.object({ id = "dagger", x = 28, y = 8 });
des.finalize_level();
u.uhpmax = 400;
u.uhp = 400;
