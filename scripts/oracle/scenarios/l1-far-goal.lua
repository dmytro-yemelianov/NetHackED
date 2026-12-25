-- a leashed pet left behind a wall is dragged
--@include mgroom
des.monster({ id = "little dog", x = 11, y = 5, peaceful = 1, inventory = function() end });
u.giveobj(obj.new("uncursed leash"));
des.terrain(13,4,"|"); des.terrain(13,5,"|"); des.terrain(13,6,"|");
