--@include mgroom
-- mirror-mon-orc: aimed at a hill orc (use_mirror, the monster arms)
u.giveobj(obj.new("uncursed mirror"));
des.monster({ id = "hill orc", x = 11, y = 5, asleep = 0, peaceful = 0 });
