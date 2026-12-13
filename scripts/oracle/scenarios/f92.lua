-- f92: a lit room; the hero at the west end; a rock mole at the east end; a stack of 8 worthless glass
-- gems on each square of the column west of it (the mole walks toward the hero and onto one). A rock mole
-- likes gems but has no hands: can_carry (mon.c:2018) gives 1 of a stack, so mpickstuff splits the stack.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
-------------------
|.................|
|.................|
|.................|
|.................|
|.................|
-------------------]] });
des.region({ region = {1,1,17,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 300; u.uhpmax = 300;
des.monster({ id = "rock mole", x = 20, y = 5, peaceful = 0, asleep = 0 });
for y = 3, 7 do
  des.object({ id = "worthless piece of white glass", quantity = 8, x = 19, y = y });
end
