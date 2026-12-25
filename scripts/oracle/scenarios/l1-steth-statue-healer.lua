-- a healer and a statue with contents
--@include mgroom
des.object({ id = "statue", montype = "hill giant", x = 11, y = 5, contents = function() des.object("dagger") end });
u.giveobj(obj.new("uncursed stethoscope"));
