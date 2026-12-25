--@include mgroom
-- detect-doors: a wand of secret door detection finds everything hidden (findit)
u.giveobj(obj.new("uncursed wand of secret door detection"));
des.terrain(12,5,"-"); des.terrain(12,4,"-"); des.door({ state = "secret", x = 12, y = 5 });
des.terrain(8,5,"S"); des.terrain(7,5,"#");
des.trap({ type = "rust", x = 10, y = 3 }); des.trap({ type = "pit", x = 10, y = 7 }); des.trap({ type = "rust", x = 13, y = 7 });
des.monster({ id = "rock piercer", x = 11, y = 6, asleep = 1, peaceful = 0 });
des.monster({ id = "lurker above", x = 9, y = 4, asleep = 1, peaceful = 0 });
des.monster({ id = "giant mimic", x = 9, y = 6, asleep = 1, peaceful = 0 });
des.monster({ id = "stalker", x = 11, y = 4, asleep = 1, peaceful = 0 });
