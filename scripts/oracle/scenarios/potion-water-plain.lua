--@include mgroom
-- potion-water-plain: plain water at a plain monster (potionhit POT_WATER)
u.giveobj(obj.new("uncursed potion of water"));
des.monster({ id = "hill giant", x = 11, y = 5, peaceful = 0, asleep = 1 });
