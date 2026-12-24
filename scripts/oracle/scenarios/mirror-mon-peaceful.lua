--@include mgroom
-- mirror-mon-peaceful: aimed at a gnome (use_mirror, the monster arms)
u.giveobj(obj.new("uncursed mirror"));
des.monster({ id = "gnome", x = 11, y = 5, asleep = 0, peaceful = 1 });
