--@include mgroom
-- offer-high-other: sacrifice: a corpse on another high altar (desecrate_altar)
des.region({ region = {8,3,14,7}, lit = 1, type = "temple", filled = 1 });
des.altar({ x = 10, y = 5, align = "law", type = "sanctum" });
des.object({ id = "corpse", montype = "soldier ant", x = 10, y = 5 });
