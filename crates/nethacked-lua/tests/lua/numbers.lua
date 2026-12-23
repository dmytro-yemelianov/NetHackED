print(1, 1.0, -0.0, 3 / 2, 4 / 2, 2 ^ 2, 7 // 2, -7 // 2, 7 // -2, 7 % -2, -7 % 2)
print(7.5 // 2, -7.5 // 2.0, 7.5 % -2, -7.5 % 2, 5.0 % 5)
print(1 == 1.0, 1 < 1.5, 2 > 1.5, -1 <= -1.0, 3 == 3.5)
print(math.maxinteger + 1 == math.mininteger, math.mininteger - 1 == math.maxinteger)
print(math.mininteger // -1, math.mininteger % -1, -math.mininteger)
print(9007199254740993 < 9007199254740992.0, 9007199254740993 == 9007199254740992.0)
print(1 << 4, 256 >> 4, -1 >> 60, 1 << 64, 6 & 3, 6 | 3, 6 ~ 3, ~5, 3.0 & 1)
print(0x10, 0xff, 1e2, 3.5e-1, .5, 0x1p4, 100000000000000000000)
print(10 .. 20, 1.5 .. "x", -0.5 .. "")
print("10" + 1, "3.0" + 1, "0x10" + 0, " 5 " * 2, "10" // "3", -"2")
print(tonumber("10"), tonumber("1.5"), tonumber("abc"), tonumber("0x1A"), tonumber("  -7  "))
print(tonumber("ff", 16), tonumber("101", 2), tonumber("9", 8), tonumber(""), tonumber("1e1"))
print(1 / 0, -1 / 0, math.huge, 10.0 // 0.0)
print(math.floor(3.7), math.floor(-3.5), math.floor(5), math.ceil(3.2), math.abs(-3), math.abs(-3.5))
print(math.max(1, 3, 2), math.min(1.5, 1), math.fmod(7, -3), math.sqrt(16))
print(math.type(1), math.type(1.0), math.type("1"), math.tointeger(8.0), math.tointeger(8.5))
print(1e15, 2 ^ 31, 123456789.125, 1e-7, -1.25e100)
local t = {}
t[1.0] = "one"; t[2] = "two"
print(t[1], t[2.0], #t)
for i = 1, 3 do io = i end
print(io)
for i = 1.0, 2 do print("float loop", i) end
for i = 1, 2.5 do print("float limit", i) end
for i = 3, 1, -1 do print("down", i) end
for i = 1, 0 do print("never") end
for i = math.maxinteger - 1, math.maxinteger do print(i) end
for i = 0.5, 1.5, 0.5 do print(i) end
-- numeric `for` converts strings; bitwise operators do not
for i = "1", 2 do print(i) end
for i = 1, "2" do print(i) end
for i = 1, "2.5" do print(i) end
for i = 1, 2, "1" do print(i) end
print(pcall(function() local a = "5" return 1 & a end))
print(pcall(function() local a = "5" return ~a end))
print(pcall(function() local a, b = "3", "5" return a | b end))
print(pcall(function() local a = "3" return a | 5 end))
print(pcall(function() local a = "x" return 3 | a end))
print(pcall(function() local a = "z" return a & 1 end))
print(pcall(function() return 1.5 & 1 end))
print(pcall(function() for i = 1, "x" do end end))
print(pcall(function() for i = {}, 2 do end end))
print(pcall(function() for i = 1, 2, nil do end end))
print(pcall(function() for i = 1, "x", 0 do end end))
print(pcall(function() for i = "x", 2, 0.0 do end end))
print(pcall(function() for i = 1, 10, "0" do end end))
