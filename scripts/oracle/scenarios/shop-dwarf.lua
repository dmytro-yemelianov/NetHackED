-- shop-dwarf: a general store (lib/shoproom) with its door closed; a hostile dwarf
-- with a pick-axe at (19,7) on the floor below its south wall, the hero at (19,3) in
-- the shop's corner with 400 hit points.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = true });
--@include shoproom
shoproom("shop", "closed");
des.teleport_region({ region = {19,3,19,3}, region_islev = true, dir = "both" });
des.monster({ id = "dwarf", x = 1, y = 5, peaceful = 0, inventory = function()
  des.object({ id = "pick-axe", buc = "uncursed" });
end });
des.finalize_level();
u.clear_inventory();
u.uhpmax = 400;
u.uhp = 400;
