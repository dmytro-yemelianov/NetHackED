--@include mgroom
-- offer-fake-high: sacrifice: the plastic imitation on the own high altar (offer_fake_amulet)
u.giveobj(obj.new("uncursed cheap plastic imitation of the Amulet of Yendor"));
des.region({ region = {8,3,14,7}, lit = 1, type = "temple", filled = 1 });
des.altar({ x = 10, y = 5, align = "neutral", type = "sanctum" });
