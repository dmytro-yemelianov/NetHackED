--@include mgroom
-- potion-breathe-restore-cursed: cursed restore ability vapour
u.giveobj(obj.new("cursed potion of restore ability"));
des.monster({ id = "hill giant", x = 11, y = 5, asleep = 1, peaceful = 0 });
