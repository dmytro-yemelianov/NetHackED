-- a leashed pet by a trap
--@include mgroom
des.monster({ id = "little dog", x = 11, y = 5, peaceful = 1, inventory = function() end });
u.giveobj(obj.new("uncursed leash"));
des.trap("pit", 12, 5);
