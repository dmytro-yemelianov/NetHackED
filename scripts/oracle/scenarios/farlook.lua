-- farlook: hero at (10,5) on a lit floor. In row 5, from the third square east
-- on: unseen potions, scrolls, gems, spellbooks, gold and darts. Around her, each
-- in free sight: things in a wall, a closed door, a tree, solid stone and again
-- a tree. Next to her in row 6: a potion.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.clear_inventory();
local row = { "3 uncursed potions of booze", "2 uncursed scrolls of fire",
              "2 uncursed rubies", "uncursed spellbook of sleep",
              "5 gold pieces", "2 uncursed +0 darts" };
for i, w in ipairs(row) do
  obj.new(w):placeobj(u.ux + 2 + i, u.uy);
end
for _, at in ipairs({ {13,3}, {13,7}, {13,2}, {13,8} }) do
  obj.new("uncursed +0 dagger"):placeobj(at[1], at[2]);
end
obj.new("uncursed apple"):placeobj(10, 2);
des.terrain(13, 3, "|");
des.door({ x = 13, y = 7, state = "closed" });
des.terrain(13, 2, "T");
des.terrain(13, 8, " ");
des.terrain(10, 2, "T");
obj.new("uncursed potion of booze"):placeobj(11, 6);
