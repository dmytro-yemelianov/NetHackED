--@include mgroom
-- potion-oil-lit: lit oil explodes (potionhit POT_OIL)
u.giveobj(obj.new("uncursed potion of oil"));
des.monster({ id = "hill giant", x = 11, y = 5, asleep = 1, peaceful = 0 });
