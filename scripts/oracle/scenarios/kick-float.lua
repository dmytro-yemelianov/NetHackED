-- kick-float: a floating hero, her back to the wall, kicks a newt
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.terrain(70, 18, ".");
des.map({ x = 5, y = 3, map = [[
----
|..|
----]] });
des.region({ region = {1,1,2,1}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {6,4,6,4}, region_islev = true, dir = "both" });
des.levregion({ region = {70,18,70,18}, region_islev = true, type = "branch" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.monster({ id = "newt", x = 7, y = 4, peaceful = 0, asleep = 0 });
u.giveobj(obj.new("uncursed ring of levitation"));
