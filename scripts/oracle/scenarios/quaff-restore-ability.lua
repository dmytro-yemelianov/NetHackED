-- quaff-restore-ability: hero at (10,5) on a lit floor with an uncursed potion
-- of restore ability and, added last, an uncursed potion of sickness, which
-- costs her 3-6 points of a random attribute.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.giveobj(obj.new("uncursed potion of restore ability"));
u.giveobj(obj.new("uncursed potion of sickness"));
