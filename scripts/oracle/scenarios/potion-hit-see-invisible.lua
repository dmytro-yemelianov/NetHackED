--@include mgroom
-- potion-hit-see-invisible: see invisible thrown at an adjacent monster (potionhit, potionbreathe)
u.giveobj(obj.new("uncursed potion of see invisible"));
des.monster({ id = "hill giant", x = 11, y = 5, asleep = 1, peaceful = 0 });
