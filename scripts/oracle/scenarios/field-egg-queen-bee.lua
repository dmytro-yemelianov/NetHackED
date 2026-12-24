--@include mgroom
-- field-egg-queen-bee: a queen bee knows the eggs of killer bees
u.giveobj(obj.new("uncursed ring of polymorph control"));
des.trap({ type = "polymorph", x = 11, y = 5 });
des.object({ id = "egg", montype = "killer bee", x = 11, y = 5 });
