--@include mgroom
-- detect-doors-one: one secret door
u.giveobj(obj.new("uncursed wand of secret door detection"));
des.terrain(12,5,"-"); des.door({ state = "secret", x = 12, y = 5 });
