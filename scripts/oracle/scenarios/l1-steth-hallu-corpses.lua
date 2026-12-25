-- hallucinating over two corpses
--@include mgroom
des.object({ id = "corpse", montype = "jackal", x = 11, y = 5 });
des.object({ id = "corpse", montype = "newt", x = 11, y = 5 });
u.giveobj(obj.new("uncursed stethoscope"));
