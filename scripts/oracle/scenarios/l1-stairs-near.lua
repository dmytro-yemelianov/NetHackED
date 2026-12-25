-- down the stairs with her pet beside her
--@include mgroom
des.monster({ id = "little dog", x = 11, y = 5, peaceful = 1, inventory = function() end });
u.giveobj(obj.new("uncursed leash"));
des.stair("down", 10, 5);
