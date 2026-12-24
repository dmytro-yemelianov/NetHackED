--@include mgroom
-- potion-water-holy-zombie: holy water at a zombie (potionhit POT_WATER)
u.giveobj(obj.new("blessed potion of water"));
des.monster({ id = "human zombie", x = 11, y = 5, peaceful = 0, asleep = 1 });
