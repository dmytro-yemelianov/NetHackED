-- O1 (M6c): the hero's four relics, in this order: the Bell (a), the
-- Candelabrum (b), the Book (c), then CANDLES wax candles (d). BUC names the
-- blessing of the Bell and of the Candelabrum.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
u.uhpmax = 900; u.uhp = 900;
u.clear_inventory();
u.giveobj(obj.new(BELL .. " Bell of Opening"));
u.giveobj(obj.new(CAND .. " Candelabrum of Invocation"));
u.giveobj(obj.new("uncursed Book of the Dead"));
u.giveobj(obj.new(CANDLES .. " uncursed wax candles"));
