--@include mgroom
-- potion-hit-extra-healing: extra healing thrown at an adjacent monster (potionhit, potionbreathe)
u.giveobj(obj.new("uncursed potion of extra healing"));
des.monster({ id = "hill giant", x = 11, y = 5, asleep = 1, peaceful = 0 });
