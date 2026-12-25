--@include mgroom
-- poly-dragon-control: dragon armour with control: the dragon class
u.giveobj(obj.new("uncursed red dragon scale mail"));
u.giveobj(obj.new("uncursed ring of polymorph control"));
des.trap({ type = "polymorph", x = 11, y = 5 });
