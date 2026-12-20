-- shop-striking: a general store (lib/shoproom, door open), the hero at (21,9)
-- outside it with a wand of striking, 500 gold pieces and 400 hit points.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = true });
--@include shoproom
shoproom("shop", "open");
des.finalize_level();
u.clear_inventory();
u.giveobj(obj.new("uncursed wand of striking"));
u.giveobj(obj.new("500 gold pieces"));
u.uhpmax = 400;
u.uhp = 400;
