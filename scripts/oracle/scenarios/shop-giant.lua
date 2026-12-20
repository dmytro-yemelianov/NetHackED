-- shop-giant: a general store (lib/shoproom) with its door closed and locked; a
-- hostile hill giant at (21,8) outside it, the hero at (19,3) in the shop's corner
-- with 400 hit points.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = true });
--@include shoproom
shoproom("shop", "locked");
des.teleport_region({ region = {19,3,19,3}, region_islev = true, dir = "both" });
des.monster({ id = "hill giant", x = 3, y = 6, peaceful = 0 });
des.finalize_level();
u.clear_inventory();
u.uhpmax = 400;
u.uhp = 400;
