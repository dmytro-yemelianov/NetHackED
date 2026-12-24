--@include mgroom
-- wand-break-dig-trap: digging wand over a trap
u.giveobj(obj.new("uncursed wand of digging"));
des.trap({ type = "rust", x = 11, y = 5 }); des.trap({ type = "pit", x = 9, y = 5 });
