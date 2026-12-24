--@include mgroom
-- poly-states-mounted: riding, then polymorphed (dismount)
u.giveobj(obj.new("uncursed saddle"));
des.monster({ id = "pony", x = 11, y = 5, asleep = 0, peaceful = 1 });
