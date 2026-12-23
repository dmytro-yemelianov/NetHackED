local t = { 5, 6, 7 }
print(#t, t[1], t[3], t[4])
table.insert(t, 8)
table.insert(t, 1, 4)
table.insert(t, 3, 99)
print(table.concat(t, ","))
print(table.remove(t), table.concat(t, ","))
print(table.remove(t, 1), table.concat(t, ","))
print(table.unpack(t))
print(table.unpack(t, 2, 3))
print(#{}, #{ 1, nil }, #{ 1, 2, 3, n = 4 })
for k, v in pairs({ 10, 20, 30 }) do print("pairs", k, v) end
for k, v in pairs({ only = 1 }) do print(k, v) end
for i, v in ipairs({ 1, 2, nil, 4 }) do print("ipairs", i, v) end
local m = { a = 1, b = 2, c = 3, d = 4 }
local seen = 0
for k, v in pairs(m) do m[k] = nil; seen = seen + v end
print(seen, next(m))
print(next({ 7 }))
print(next({ 7 }, 1))
local s = {}
for i = 1, 200 do s[#s + 1] = i end
print(#s, s[200])
for i = 200, 101, -1 do s[i] = nil end
print(#s)
local keys = {}
keys[true] = "yes"; keys[2.5] = "half"; keys[-1] = "neg"; keys["2"] = "str"; keys[2] = "int"
print(keys[true], keys[2.5], keys[-1], keys["2"], keys[2])
local big = { 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
   21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40,
   41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, [1] = "x", [52] = "y" }
print(big[1], big[52], #big)
local sq = {}
sq[1] = { x = 1, y = 2 }
sq[1].x = sq[1].x + 10
print(sq[1].x, sq[1].y)
_G.zed = 3
print(zed, _G._G.zed, _G["print"] == print)
-- table.remove of a nil still erases the last place
local r = { 1, nil, 3 }
print(table.remove(r, 2), r[2], r[3], #r)
r = { 1, 2, nil, 4 }
print(table.remove(r, 3), r[3], r[4], #r)
print(table.remove({}, 0), table.remove({ 1 }, 2))
-- the length of a constructor with nils, as `luaH_getn` finds it
print(#{ 1, 2, 3, nil, 5, nil }, #{ 1, nil, 3, nil }, #{ 1, nil, 3 }, #{ nil, nil, 3, nil, nil })
local function nothing() return nil end
print(#{ 1, nil, 3, nothing() }, #{ 1, 2, 3, nil, 5, nothing() })
