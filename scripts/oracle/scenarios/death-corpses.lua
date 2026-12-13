-- death-corpses: the hero kills a ring of monsters standing around her, each with 1 hit point: a gas spore (it explodes), an acid blob, a human zombie and a gnome mummy (they leave corpses
-- of what they were: undead_to_corpse), a peaceful gnome, a floating eye, a lichen, a newt (xkilled, corpse_chance, mondead, m_detach)
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
---------------------
|...................|
|...................|
|...................|
|...................|
|...................|
---------------------]] });
des.region({ region = {1,1,19,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {12,5,12,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.monster({ id = "gas spore", x = 13, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "acid blob", x = 13, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "human zombie", x = 13, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome mummy", x = 12, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome", x = 12, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "lichen", x = 11, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "newt", x = 11, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "floating eye", x = 11, y = 4, peaceful = 0, asleep = 0 });
