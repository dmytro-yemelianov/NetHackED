-- a corpse on a statue
--@include mgroom
des.object({ id = "statue", montype = "gnome", x = 11, y = 5 });
des.object({ id = "corpse", montype = "jackal", x = 11, y = 5 });
u.giveobj(obj.new("uncursed stethoscope"));
