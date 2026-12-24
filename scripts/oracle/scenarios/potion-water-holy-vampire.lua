--@include mgroom
-- potion-water-holy-vampire: holy water at a vampire (potionhit POT_WATER)
u.giveobj(obj.new("blessed potion of water"));
des.monster({ id = "vampire", x = 11, y = 5, peaceful = 0, asleep = 1 });
