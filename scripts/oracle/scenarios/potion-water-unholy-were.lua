--@include mgroom
-- potion-water-unholy-were: unholy water at a werejackal (potionhit POT_WATER)
u.giveobj(obj.new("cursed potion of water"));
des.monster({ id = "werejackal", x = 11, y = 5, peaceful = 0, asleep = 1 });
