--@include mgroom
-- potion-water-holy-were: holy water at a werewolf in wolf form (potionhit POT_WATER)
u.giveobj(obj.new("blessed potion of water"));
des.monster({ id = "werewolf", x = 11, y = 5, peaceful = 0, asleep = 1 });
