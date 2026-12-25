--@include mgroom
-- potion-para-near: paralysis vapour, thrown near (potionbreathe)
u.giveobj(obj.new("uncursed potion of paralysis"));
des.monster({ id = "hill giant", x = 11, y = 5, asleep = 1, peaceful = 0 });
