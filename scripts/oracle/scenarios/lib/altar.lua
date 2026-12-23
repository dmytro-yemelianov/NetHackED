-- O1 (M6c): a lit room with one altar at (10,5); the file that includes this
-- sets ALIGN ("law", "neutral", "chaos", "noalign"), KIND ("altar" or
-- "sanctum": the high altar) and OBJ (what she carries, the last thing)
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {9,5,9,5}, region_islev = true, dir = "both" });
des.terrain(70,18,".");des.levregion({ region = {70,18,70,18}, region_islev = true, type = "branch" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
des.altar({ x = 10, y = 5, align = ALIGN, type = KIND });
u.uhpmax = 900; u.uhp = 900;
u.clear_inventory();
u.giveobj(obj.new(OBJ));
