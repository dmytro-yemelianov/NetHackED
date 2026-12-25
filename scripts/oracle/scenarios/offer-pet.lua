--@include mgroom
-- offer-pet: sacrifice: the corpse of a former pet
u.giveobj(obj.new("uncursed wand of death"));
u.giveobj(obj.new("uncursed tripe ration"));
des.altar({ x = 11, y = 5, align = "neutral", type = "altar" });
des.monster({ id = "little dog", x = 11, y = 5, asleep = 0, peaceful = 1 });
