--@include mgroom
-- mirror-mon-nymph: aimed at a water nymph (use_mirror, the monster arms)
u.giveobj(obj.new("uncursed mirror"));
des.monster({ id = "water nymph", x = 11, y = 5, asleep = 0, peaceful = 0 });
