--@include mgroom
-- potion-breathe-restore: restore ability vapour after a lost strength
u.giveobj(obj.new("blessed potion of restore ability"));
des.monster({ id = "hill giant", x = 11, y = 5, asleep = 1, peaceful = 0 });
