--@include mgroom
-- potion-water-holy-peaceful: holy water at a peaceful creature (potionhit POT_WATER)
u.giveobj(obj.new("blessed potion of water"));
des.monster({ id = "gnome", x = 11, y = 5, peaceful = 1, asleep = 1 });
