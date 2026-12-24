--@include mgroom
-- mirror-mon-medusa: aimed at a Medusa (use_mirror, the monster arms)
u.giveobj(obj.new("uncursed mirror"));
des.monster({ id = "Medusa", x = 11, y = 5, asleep = 0, peaceful = 0 });
