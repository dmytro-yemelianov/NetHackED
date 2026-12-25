--@include mgroom
-- offer-high-own: sacrifice: a corpse on the own high altar, high altar is own
des.region({ region = {8,3,14,7}, lit = 1, type = "temple", filled = 1 });
des.altar({ x = 10, y = 5, align = "neutral", type = "sanctum" });
des.object({ id = "corpse", montype = "soldier ant", x = 10, y = 5 });
