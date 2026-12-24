--@include mgroom
-- wand-break-secret-door-detection: breaking a wand of secret door detection (do_break_wand)
u.giveobj(obj.new("uncursed wand of secret door detection"));
des.monster({ id = "hill giant", x = 11, y = 5, asleep = 1, peaceful = 0 });
des.monster({ id = "kobold", x = 10, y = 4, asleep = 1, peaceful = 0 });
des.object({ id = "dagger", x = 9, y = 5 });
des.object({ id = "food ration", x = 10, y = 6 });
des.object({ id = "rock", x = 10, y = 6 });
des.object({ id = "potion of water", x = 11, y = 4 });
