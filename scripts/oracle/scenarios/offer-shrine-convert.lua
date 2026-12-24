--@include mgroom
-- offer-shrine-convert: sacrifice: another shrine with a priest, converted or not (angry_priest)
des.region({ region = {8,3,14,7}, lit = 1, type = "temple", filled = 1 });
des.altar({ x = 10, y = 5, align = "law", type = "shrine" });
des.object({ id = "corpse", montype = "soldier ant", x = 10, y = 5 });
