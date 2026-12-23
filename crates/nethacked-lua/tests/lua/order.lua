-- Evaluation order, with a tracing function: each script line prints the
-- order in which its parts ran.
local log = {}
local function t(name, v)
   log[#log + 1] = name
   return v
end
local function done(label)
   print(label, table.concat(log, " "))
   log = {}
end
local function f(...) return ... end

f(t("a", 1), t("b", 2), t("c", 3)); done("args")
t("f", f)(t("x", 1), t("y", 2)); done("callee first")
local o = { m = function(self, a, b) return a end }
t("obj", o):m(t("p", 1), t("q", 2)); done("method")
local _ = t("l", 1) + t("r", 2) * t("s", 3); done("arith")
_ = t("l", 1) < t("r", 2); done("lt")
_ = t("l", 1) > t("r", 2); done("gt")
_ = t("l", 1) >= t("r", 2); done("ge")
_ = t("a", "a") .. t("b", "b") .. t("c", "c"); done("concat")
_ = t("a", false) and t("b", 1); done("and false")
_ = t("a", true) or t("b", 1); done("or true")
_ = t("a", nil) or t("b", nil) or t("c", 3); done("or chain")
_ = -t("u", 1) ^ t("v", 2); done("unary pow")
_ = { t("1", 1), x = t("x", 2), [t("k", "k")] = t("kv", 3), t("2", 4) }; done("constructor")
_ = { n = t("n", 1), t("i", 2), m = t("m", 3) }; done("named between")
local mixed = { [1] = "keyed", "positional" }; print("keyed loses", mixed[1])
local nested = { a = { t("p", 1), b = t("q", 2) }, t("r", 3) }; done("nested")
local tb = {}
t("t", tb)[t("k", 1)] = t("v", 2); done("index assign")
t("t1", tb).x, t("t2", tb)[t("k2", 2)] = t("v1", 1), t("v2", 2); done("multi assign")
local a, b = t("v1", 1), t("v2", 2), t("v3", 3); done("extra values")
for i = t("start", 1), t("stop", 2), t("step", 1) do end; done("for")
_ = t("t", tb)[t("k", "x")]; done("index")
for k, v in ipairs(t("list", { 1 })) do t("body", 0) end; done("generic for")

local x, y = 1, 1
x, x = 1, 2; print("same local twice", x)
local arr = {}
local i = 1
i, arr[i] = 2, "v"; print("index read before values", i, arr[1], arr[2])
local u = { 0, 0 }
u[1], u[1] = 5, 6; print("same slot twice", u[1])

-- a local operand is read when the operator runs, an upvalue when reached
local n = 1
local function bump() n = n + 10; return 1 end
print("local plus call", n + bump())
n = 1; print("concat copies", n .. bump())
n = 1; print("local compare", n < bump(), n)
n = 1; print("arguments copy", f(n, bump()))
n = 1; print("constructor copies", ({ n, bump() })[1])
local up = 1
local function change() up = 100; return 1 end
local function read() return up + change() end
print("upvalue first", read())
g = 1
local function setg() g = 100; return 1 end
print("global first", g + setg())
local box = { 10 }
local function swap() box = { 20 }; return 1 end
local function get() return box[swap()] end
print("upvalue table first", get())
local function getl()
   local tab = { 10 }
   local function sw() tab = { 20 }; return 1 end
   return tab[sw()]
end
print("local table after key", getl())

local function many() return 1, 2, 3 end
print(many())
print((many()))
print(many(), 10)
print(10, many())
print(#{ many(), many() })
print(select("#", many(), nil))
print(select(2, "a", "b", "c"))
print(select(-1, "a", "b", "c"))

-- where an assignment reads its table: a local or an upvalue may change first
do
   local tab, other = {}, {}
   local function swap(v) tab = other; return v end
   local first = tab
   tab[swap("k")] = 1; print("up computed key", first.k, other.k)
   tab, other = {}, {}; first = tab
   tab.x = swap(2); print("up constant key", first.x, other.x)
   tab, other = {}, {}; first = tab
   tab[1] = swap(3); print("up number key", first[1], other[1])
end
local function locals()
   local tab, other = {}, {}
   local function swap(v) tab = other; return v end
   local first = tab
   tab[swap("k")] = 1; print("local computed key", first.k, other.k)
   tab, other = {}, {}; first = tab
   tab[1] = swap(3); print("local value", first[1], other[1])
   local key = "a"
   local function move(v) key = "b"; return v end
   local r = {}
   r[key] = move(1); print("local key", r.a, r.b)
   key = "a"
   r, key = {}, move("z"); print("assigned key", next(r))
end
locals()
-- a multiple assignment copies a table or key only for a LATER target
do
  local i = 1
  local t = { 10, 20 }
  local function f() i = 2 return 99 end
  i, t[i] = 5, f()
  print(i, t[1], t[2])
end
do
  local i = 1
  local t, u = {}, {}
  local function f() i = 2 return 1 end
  t[i], u[f()], i = 7, 8, 9
  print(i, t[1], t[2], u[1])
end
do
  local a, b = {}, {}
  local t = a
  local function g()
    local function f() t = b return 1 end
    t, t.x = 0, f()
    print(a.x, b.x)
    t = a
    t.y, t = f(), 0
    print(a.y, b.y)
  end
  g()
end
