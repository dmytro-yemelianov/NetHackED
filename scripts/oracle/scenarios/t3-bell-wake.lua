-- the ringing wakes a sleeper
--@include mgroom
u.giveobj(obj.new("uncursed bell"));des.monster({ id = "jackal", x = 14, y = 5, peaceful = 0, asleep = 1, inventory = function() end });
