--@include mgroom
-- wand-break-opening-stuck: breaking a wand of opening while held
u.giveobj(obj.new("uncursed wand of opening"));
des.monster({ id = "owlbear", x = 11, y = 5, asleep = 0, peaceful = 0 });
