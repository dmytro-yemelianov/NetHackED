-- shop-sell: a general store (lib/shoproom, door open) and the hero at (21,9) below
-- it with a dagger, a scroll of light and a cursed potion of water, 100 gold
-- pieces; a sack holding an apple and a scroll of earth lies under her
-- (outside the shop, so it is hers when she picks it up).
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = true });
--@include shoproom
shoproom("shop", "open");
des.object({ id = "sack", x = 3, y = 7, buc = "uncursed", contents = function()
  des.object({ id = "apple", buc = "uncursed" });
  des.object({ id = "scroll of earth", buc = "uncursed" });
end });
des.finalize_level();
u.clear_inventory();
for _, w in ipairs({ "uncursed +0 dagger", "uncursed scroll of light",
                     "cursed potion of water", "100 gold pieces" }) do
  u.giveobj(obj.new(w));
end
