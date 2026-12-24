--@include mgroom
-- engrave-wand-add-digging: a wand of digging adds to a like engraving
u.giveobj(obj.new("uncursed wand of digging"));
des.engraving({ coord = {10,5}, type = "engrave", text = "ad aerarium" });
