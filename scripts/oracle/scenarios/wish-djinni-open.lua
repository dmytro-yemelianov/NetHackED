-- wish-djinni-open: hero at (10,5) on a lit floor, alone, with a blessed magic
-- lamp added last. `mongen` stays on, or makemon would give no djinni; the
-- level's `nomongen` keeps the others away.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.giveobj(obj.new("blessed magic lamp"));
-- a farlook names the square
nh.parse_config("OPTIONS=autodescribe,whatis_coord:map");
