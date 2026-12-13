-- walk-unseen: a lit room with the hero at (8,5), a blessed potion of
-- invisibility and a cloak of displacement in her pack; a jackal, a goblin and
-- a hill orc are awake in the room. The script quaffs and wears them in turn.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
-------------------
|.................|
|.................|
|.................|
|.................|
|.................|
-------------------]] });
des.region({ region = {1,1,17,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 120; u.uhpmax = 120;
u.giveobj(obj.new("blessed potion of invisibility"));
u.giveobj(obj.new("uncursed +0 cloak of displacement"));
des.monster({ id = "jackal", x = 18, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "goblin", x = 18, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "hill orc", x = 20, y = 5, peaceful = 0, asleep = 0 });
