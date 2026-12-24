--@include mgroom
-- mirror-mon-vampire: aimed at a vampire (use_mirror, the monster arms)
u.giveobj(obj.new("uncursed mirror"));
des.monster({ id = "vampire", x = 11, y = 5, asleep = 0, peaceful = 0 });
