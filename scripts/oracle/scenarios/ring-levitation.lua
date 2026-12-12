-- ring-levitation: hero at (10,5) on a lit floor, on the down stairs, with
-- an uncursed ring of levitation.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
des.stair("down", 10, 5);
u.giveobj(obj.new("uncursed ring of levitation"));
