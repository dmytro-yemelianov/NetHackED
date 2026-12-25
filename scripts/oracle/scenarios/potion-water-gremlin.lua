--@include mgroom
-- potion-water-gremlin: water splits a gremlin (potionhit POT_WATER)
u.giveobj(obj.new("uncursed potion of water"));
des.monster({ id = "gremlin", x = 11, y = 5, peaceful = 0, asleep = 1 });
