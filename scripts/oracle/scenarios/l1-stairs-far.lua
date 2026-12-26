-- a pet far off stays her on the stairs
--@include mgroom
des.monster({ id = "little dog", x = 14, y = 5, peaceful = 1, inventory = function() end });u.giveobj(obj.new("uncursed leash"));
des.stair("down", 10, 5);
