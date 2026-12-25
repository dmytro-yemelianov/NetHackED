--@include mgroom
-- potion-water-holy-demon: holy water at a demon (potionhit POT_WATER)
u.giveobj(obj.new("blessed potion of water"));
des.monster({ id = "water demon", x = 11, y = 5, peaceful = 0, asleep = 1 });
