local V = {}
V.__index = V
V.__add = function(a, b) return setmetatable({ n = a.n + b.n }, V) end
V.__sub = function(a, b) return "sub" end
V.__band = function(a, b) return "band" end
V.__bor = function(a, b) return "bor" end
V.__bxor = function(a, b) return "bxor" end
V.__bnot = function(a) return "bnot" end
V.__unm = function(a) return "unm" end
V.__eq = function(a, b) return a.n == b.n end
V.__lt = function(a, b) print("lt", a.n, b.n); return a.n < b.n end
V.__le = function(a, b) return a.n <= b.n end
V.__len = function(a) return a.n end
V.__concat = function(a, b) return "cat" end
V.__call = function(self, x) return self.n + x end
V.__tostring = function(a) return "V(" .. a.n .. ")" end
function V:double() return self.n * 2 end
local function v(n) return setmetatable({ n = n }, V) end
local a, b = v(1), v(2)
print((a + b).n, a - b, a & b, a | b, a ~ b, ~a, -a)
print(a == b, a == v(1), a ~= b)
print(a < b, a > b, a <= b, a >= b)
print(#a, a .. "x", "x" .. a, a(10), tostring(b), b:double())
print(getmetatable(a) == V)
local logged = {}
local p = setmetatable({}, {
   __index = function(t, k) return k .. "?" end,
   __newindex = function(t, k, val) logged[#logged + 1] = k end,
})
p.z = 1
print(p.q, logged[1])
local chain = setmetatable({}, { __index = setmetatable({ deep = 1 }, { __index = { deeper = 2 } }) })
print(chain.deep, chain.deeper, chain.none)
