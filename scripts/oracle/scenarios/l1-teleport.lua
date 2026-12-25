-- a teleport scroll drags her pet
--@include mgroom
des.monster({ id = "little dog", x = 11, y = 5, peaceful = 1, inventory = function() end });
u.giveobj(obj.new("uncursed leash"));
u.giveobj(obj.new("blessed scroll of teleportation"));
