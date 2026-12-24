--@include mgroom
-- mirror-mon-invisible: aimed at a stalker (use_mirror, the monster arms)
u.giveobj(obj.new("uncursed mirror"));
des.monster({ id = "stalker", x = 11, y = 5, asleep = 0, peaceful = 0 });
