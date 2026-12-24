--@include mgroom
-- engrave-wand-add-lightning: a wand of lightning adds to a like engraving
u.giveobj(obj.new("uncursed wand of lightning"));
des.engraving({ coord = {10,5}, type = "burn", text = "ad aerarium" });
