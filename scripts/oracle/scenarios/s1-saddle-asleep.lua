-- saddling wakes a frozen mount
--@include mgroom
des.monster({ id = "pony", x = 11, y = 5, peaceful = 1, inventory = function() end, asleep = 1 });u.giveobj(obj.new("uncursed saddle"));
