--@include mgroom
-- mirror-mon-asleep: a sleeping monster
u.giveobj(obj.new("uncursed mirror"));
des.monster({ id = "hill orc", x = 11, y = 5, asleep = 1, peaceful = 0 });
