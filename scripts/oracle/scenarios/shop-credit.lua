-- shop-credit: a general store (lib/shoproom, door open) and the hero at (21,9) below
-- it with 100 gold pieces; a sack holding an apple and 30 gold pieces lies under her
-- (outside the shop, so it is hers when she picks it up); 200 gold pieces of the shop
-- lie at (22,4).
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = true });
--@include shoproom
shoproom("shop", "open");
des.object({ id = "sack", x = 3, y = 7, buc = "uncursed", contents = function()
  des.object({ id = "apple", buc = "uncursed" });
  des.object({ id = "gold piece", quantity = 30 });
end });
des.gold({ x = 4, y = 2, amount = 200 });
des.finalize_level();
u.clear_inventory();
u.giveobj(obj.new("100 gold pieces"));
