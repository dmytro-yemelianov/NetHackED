-- merge-learn: hero at (10,5) on a lit floor with the Valkyrie's kit (her
-- dagger `b` is fully known) and one uncursed +0 dagger that she knows
-- nothing about on (11,5). The dagger of the kit is put down at (10,5), the
-- other one picked up, and then the first one is picked up again: merged()
-- finds the facts of the two stacks differ ("You learn more about your items
-- by comparing them.") and the pack object is the stack that knows less.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
obj.new("uncursed +0 dagger"):placeobj(11, 5);
