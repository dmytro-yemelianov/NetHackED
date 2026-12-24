-- ball-hole: a hole takes her and her ball
if u.depth == 2 then
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
des.stair("up", 20, 8);
else
--@include mgroom
u.giveobj(obj.new("cursed scroll of punishment"));
des.trap({ type = "hole", x = 14, y = 5, victim = false });
end
