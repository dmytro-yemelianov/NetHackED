-- f91-worm: a baby purple worm one level short of growing up (m_lev_adj), a dagger in its pack,
-- and a wraith corpse on each square of the column west of it (it walks toward the hero, who is west).
des.monster({ id = "baby purple worm", x = 20, y = 5, peaceful = 0, asleep = 0, m_lev_adj = 8,
              inventory = function() des.object("dagger"); end });
for y = 3, 7 do
  des.object({ id = "corpse", montype = "wraith", x = 19, y = y });
end
