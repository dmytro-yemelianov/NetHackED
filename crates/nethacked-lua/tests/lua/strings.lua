print("a\tb\n" .. 'c\'d' .. "\65\x42\u{43}\z
       D")
print([[long
string]], [==[with ]] inside]==])
print([[
first newline skipped]])
--[[ long
comment ]] print("after comment")
--[==[
level two ]] still comment
]==] print("after level two")
print(#"abc", #"", "abc" < "abd", "Z" < "a", "a" < "aa", "" < "a")
local s = "Hello"
print(s:len(), s:sub(2, 4), s:sub(-3), s:upper(), s:lower(), ("x"):rep(3), ("ab"):rep(3, ","))
print(s:byte(1, 2), string.char(72, 105), string.sub("abc", 0), string.sub("abc", 5), ("abc"):sub(-10, 2))
print(string.format("%d %i %s %s", 3, -4, "x", nil))
print(string.format("[%5d][%-5d][%05d][%+d][%x][%X][%o][%c]", 42, 42, -42, 5, 255, 255, 8, 65))
print(string.format("[%.3f][%8.2f][%-8.2f][%g][%g][%g][%.3g]", 1 / 3, -3.14159, 2.5, 1e20, 0.0001, 100.0, 3.14159))
print(string.format("[%10s][%-10s][%.2s][%%][%e]", "ab", "ab", "abc", 12345.678))
print(string.format("%i %s", 3, "east"), string.format("%d", 3.0), string.format("%s %s", 1.5, true))
print(tostring(nil), tostring(false), tostring(12), tostring(12.5), type(tostring(1)))
print(type(nil), type(true), type(1), type(""), type({}), type(print))
