-- walk-traps-known: monsters that know the traps (monset traps: every kind seen) and ones that do not, on a room full of traps: a fire trap, a rust trap, a sleep gas trap,
-- a land mine, a teleport trap, a pit, a spiked pit, a squeaky board and a web; a fire vortex and a rust monster with their own immunities (m_harmless_trap, mon_knows_traps, mons_see_trap)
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
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.trap("fire", 12, 4);des.trap("rust", 13, 6);des.trap("sleep gas", 14, 5);des.trap("land mine", 15, 4);des.trap("teleport", 16, 6);des.trap("pit", 17, 5);des.trap("spiked pit", 18, 4);des.trap("board", 19, 6);des.trap("web", 20, 5);
des.monster({ id = "hill orc", x = 24, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "jackal", x = 24, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "fire vortex", x = 22, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "rust monster", x = 22, y = 7, peaceful = 0, asleep = 0 });
des.monster({ id = "dwarf", x = 24, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "giant spider", x = 23, y = 3, peaceful = 0, asleep = 0 });
