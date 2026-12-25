--@include mgroom
-- field-egg-cockatrice: a cockatrice knows the eggs of her kind (MV_KNOWS_EGG)
u.giveobj(obj.new("uncursed ring of polymorph control"));
des.trap({ type = "polymorph", x = 11, y = 5 });
des.object({ id = "egg", montype = "cockatrice", x = 12, y = 5 });
des.object({ id = "egg", montype = "chickatrice", x = 13, y = 5 });
