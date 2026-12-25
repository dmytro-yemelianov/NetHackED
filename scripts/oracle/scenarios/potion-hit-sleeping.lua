--@include mgroom
-- potion-hit-sleeping: sleeping thrown at an adjacent monster (potionhit, potionbreathe)
u.giveobj(obj.new("uncursed potion of sleeping"));
des.monster({ id = "hill giant", x = 11, y = 5, asleep = 1, peaceful = 0 });
