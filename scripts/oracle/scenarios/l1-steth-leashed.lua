-- a leashed pet in the status line
--@include mgroom
des.monster({ id = "little dog", x = 11, y = 5, peaceful = 1, inventory = function() end });
u.giveobj(obj.new("uncursed stethoscope"));
u.giveobj(obj.new("uncursed leash"));
