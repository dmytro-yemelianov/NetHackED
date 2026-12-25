--@include mgroom
-- potion-hit-enlightenment: enlightenment thrown at an adjacent monster (potionhit, potionbreathe)
u.giveobj(obj.new("uncursed potion of enlightenment"));
des.monster({ id = "hill giant", x = 11, y = 5, asleep = 1, peaceful = 0 });
