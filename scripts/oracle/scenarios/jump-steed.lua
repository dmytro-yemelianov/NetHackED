--@include mgroom
-- jump-steed: mounted on a sleeping steed: it will not move (jump: stucksteed)
des.monster({ id = "pony", x = 11, y = 5, peaceful = 1, inventory = function() des.object("saddle") end });
