--@include mgroom
-- engrave-wand-add-fire: a wand of fire adds to a like engraving
u.giveobj(obj.new("uncursed wand of fire"));
des.engraving({ coord = {10,5}, type = "burn", text = "ad aerarium" });
