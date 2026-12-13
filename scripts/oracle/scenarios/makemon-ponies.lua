-- makemon-ponies: 100 ponies, 100 horses and 100 warhorses made at random places: some get a saddle (makemon, put_saddle_on_mon, can_saddle)
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
local rows = { string.rep("-", 74) };
for _ = 1, 17 do rows[#rows + 1] = "|" .. string.rep(".", 72) .. "|"; end
rows[#rows + 1] = string.rep("-", 74);
des.map({ x = 3, y = 1, map = table.concat(rows, "\n") });
des.region({ region = {1,1,72,17}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 300; u.uhpmax = 300;

