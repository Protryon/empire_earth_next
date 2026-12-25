-- Check direction, selection and exclusions independently of a particular map.
package.path = "data/ai/?.lua;" .. package.path
local sites, dangerous, seen, blocked = {}, {}, {}, {}
package.loaded["classic_lua.resource"] = {
    drops = function(food) assert(not food) return sites end,
    danger_at = function(_, x) return dangerous[x] end,
    d2 = function(x, y, a, b) return (x-a)^2 + (y-b)^2 end
}
ai = {
    reach = function(x, y, a) assert(x == 40 and y == 40) return not blocked[a] end,
    seen = function(q)
        assert(q.enemy and q.armed and q.near[3] == 8 and q.limit == 1)
        return seen[q.near[1]] and {110} or {}
    end
}
local function up(fn, key)
    for i = 1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, key)
        if name == key then return value end
    end
end
local M = dofile(assert(arg[1]))
local pick = up(up(M.on_events, "militia"), "second_exit")
local function point(x, id, built)
    return {id=id or 1, x=x, y=40, built=built~=false}
end
local workers, attackers = {point(38,1), point(42,2)}, {point(35),point(37)}
local function check(x)
    return pick({}, workers, attackers, 40, 40, x, 40)
end
sites = {point(33), point(60), point(51), point(50), point(49)}
local function ids(t) return table.concat(t, ",") end
local whole = arg[2] ~= "twoways"
local function check_groups(result)
    if arg[2] == "clearway" then return end
    assert(ids(result.keep)=="" and ids(result.send)=="1,2")
end
local best = check(29)
assert(best.x == 51)
check_groups(best)
assert(not check(59))
dangerous[51] = true
assert(check(29).x == 60)
blocked[60] = true
assert(not check(29))
sites = {point(51), point(64), point(52, 1, false), point(65)}
assert(check(29).x == 64)
seen[64] = true
assert(not check(29))
seen, blocked, dangerous = {}, {}, {}
sites = {point(52)}
attackers = {point(39), point(41)}
local divided = check(29)
if whole then
    assert(not divided)
else
    assert(divided.x == 52 and ids(divided.keep)=="1" and ids(divided.send)=="2")
end
print("Withdrawal destination checks passed", arg[2])
