--@include mgroom
-- potion-water-golem: water rusts an iron golem (potionhit POT_WATER)
u.giveobj(obj.new("uncursed potion of water"));
des.monster({ id = "iron golem", x = 11, y = 5, peaceful = 0, asleep = 1 });
