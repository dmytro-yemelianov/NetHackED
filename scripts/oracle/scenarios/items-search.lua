-- items-search: monsters that like magic and tools come over wands, potions, scrolls, amulets, rings and a pick-axe on the floor; they pick up what they can use (searches_for_item, m_search_items,
-- mpickstuff)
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
des.teleport_region({ region = {24,3,24,3}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.object({ id = "wand of digging", x = 10, y = 4 });
des.object({ id = "wand of create monster", x = 11, y = 5 });
des.object({ id = "wand of sleep", x = 12, y = 6 });
des.object({ id = "potion of healing", x = 13, y = 4 });
des.object({ id = "potion of speed", x = 14, y = 5 });
des.object({ id = "potion of invisibility", x = 15, y = 6 });
des.object({ id = "scroll of teleportation", x = 16, y = 4 });
des.object({ id = "amulet of life saving", x = 17, y = 5 });
des.object({ id = "ring of invisibility", x = 18, y = 6 });
des.object({ id = "pick-axe", x = 19, y = 4 });
des.object({ id = "wand of striking", x = 20, y = 5 });
des.object({ id = "potion of sleeping", x = 21, y = 6 });
des.object({ id = "scroll of create monster", x = 22, y = 4 });
des.object({ id = "wand of speed monster", x = 23, y = 5 });
des.object({ id = "wand of polymorph", x = 23, y = 7 });
des.object({ id = "bag of holding", x = 11, y = 7 });
des.object({ id = "magic marker", x = 22, y = 6 });
des.monster({ id = "orc shaman", x = 8, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome king", x = 8, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "hobbit", x = 9, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "kobold shaman", x = 9, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "dwarf", x = 9, y = 7, peaceful = 0, asleep = 0 });
