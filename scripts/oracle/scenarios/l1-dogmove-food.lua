-- food does not draw a leashed pet far
--@include mgroom
des.monster({ id = "little dog", x = 11, y = 5, peaceful = 1, inventory = function() end });
u.giveobj(obj.new("uncursed leash"));
des.object("tripe ration", 17, 5);
