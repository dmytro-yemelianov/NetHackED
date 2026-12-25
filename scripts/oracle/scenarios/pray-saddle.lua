--@include mgroom
-- pray-saddle: mounted on a cursed saddle (TROUBLE_SADDLE)
des.monster({ id = "pony", x = 11, y = 5, peaceful = 1, inventory = function() des.object({ id = "saddle", buc = "cursed" }) end });
