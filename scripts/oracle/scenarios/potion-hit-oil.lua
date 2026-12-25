--@include mgroom
-- potion-hit-oil: oil thrown at an adjacent monster (potionhit, potionbreathe)
u.giveobj(obj.new("uncursed potion of oil"));
des.monster({ id = "hill giant", x = 11, y = 5, asleep = 1, peaceful = 0 });
