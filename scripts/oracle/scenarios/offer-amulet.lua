--@include mgroom
-- offer-amulet: sacrifice: the real Amulet on a low altar (offer_too_soon)
u.giveobj(obj.new("uncursed Amulet of Yendor"));
des.altar({ x = 10, y = 5, align = "neutral", type = "altar" });
