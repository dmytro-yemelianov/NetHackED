--@include mgroom
-- potion-hit-far-see-invisible: see invisible thrown at distance 4: no vapour
u.giveobj(obj.new("uncursed potion of see invisible"));
des.monster({ id = "hill giant", x = 14, y = 5, asleep = 1, peaceful = 0 });
