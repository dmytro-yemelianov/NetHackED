-- ball-float: she floats over a pit where her ball lies and comes down after it
--@include mgroom
u.giveobj(obj.new("cursed scroll of punishment"));
des.trap({ type = "pit", x = 12, y = 5, victim = false, seen = true });
u.giveobj(obj.new("blessed ring of levitation"));
