--@include wishsnap
-- the pack as it is: the first dump compares with it (before the level is
-- made: the level code resets the Lua state that holds nh.variable)
wish_save(wish_state())
-- wish-forms: hero at (10,5) on a lit floor with the Valkyrie kit.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end