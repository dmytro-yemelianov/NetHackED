--@include mgroom
-- potion-water-unholy-vampire: unholy water heals the undead (potionhit POT_WATER)
u.giveobj(obj.new("cursed potion of water"));
des.monster({ id = "vampire", x = 11, y = 5, peaceful = 0, asleep = 1 });
