-- f73-zombify: wish-forms with monster making allowed (a corpse that
-- revives or an egg that hatches needs makemon, which the flag mongen off
-- blocks even for a named species) but with the level's random generation
-- off ("nomongen"), so that only the monsters the test itself makes appear.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
