-- Use the full army planner and deterministic attribute order.
-- Pass an army.lua path and a minimum group size, "value" or "line".
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local army = dofile(assert(arg[1]))
local value, line = arg[2] == "value", arg[2] == "line"
local minimum = (value or line) and 14 or assert(tonumber(arg[2]))
local visited = {}
local function find(fn)
    if visited[fn] then return end
    visited[fn] = true
    for i = 1, math.huge do
        local key, child = debug.getupvalue(fn, i)
        if not key then return end
        if key == "give_improvements" then return child end
        if type(child) == "function" then
            local found = find(child)
            if found then return found end
        end
    end
end
local plan = assert(find(army.step))
local info, levels, charges, count, calls, orders, free
local function price(n)
    return {level=levels[n] or 1, max=2, food=charges[n] or 0, wood=0, stone=0, gold=0, iron=0}
end
R.class_of = function(kind)
    if kind == require("classic_lua.tune").C.citizen then return {cost={food=50}} end
    assert(kind == "line")
    return info
end
ai = {
    units = function(query)
        assert(query.type == "line")
        local units = {}
        for i = 1, math.min(query.limit or count, count) do units[i] = i end
        return units
    end,
    random = function(lo, hi)
        assert(lo == 1 and hi == 16 - calls)
        calls = calls + 1
        return hi
    end,
    class = function(name)
        if name == require("classic_lua.tune").C.citizen then return {cost={food=50}} end
        assert(name == "line")
        return info
    end,
    improve_cost = function(kind, n)
        assert(kind == "line")
        return price(n)
    end,
    improve = function(unit, n)
        assert(unit == 1)
        orders[#orders + 1] = n
        if not free and price(n).food == 0 then return "refused" end
        levels[n] = (levels[n] or 1) + 1
        return "ok"
    end
}
local function issue(settings)
    settings = settings or {}
    free = settings.free
    info = {category=settings.category or "soldier", cost={food=30, wood=0, stone=0, gold=0, iron=30}}
    levels, charges, orders = settings.levels or {}, settings.charges or {[1]=40, [9]=30, [11]=45}, {}
    count, calls = settings.count or minimum, 0
    local v = {era=settings.era or ERA.copper, stock={food=settings.food or 400}}
    local m = {t={behavior={num_improved_unit_types=1, num_improved_attributes=2}, difficulty=1,
        personality={demand_split=true}, deathmatch=settings.dm}, cp={improve_enabled=true}}
    plan(v, m, {slots={"line"}, held={}})
    assert(calls == 15, "unexpected extra random draws")
    return table.concat(orders, "/")
end
-- The normal selection is index 0 once and attack (index 1) twice.
if value or line then
    local before = line and "0/" or ""
    assert(issue() == before .. "9/1/1", "attack is already selected")
    assert(issue({charges={[1]=40, [9]=126}}) == before .. "9/1/1", "exactly 15%")
    assert(issue({charges={[1]=40, [9]=127}}) == "0/1/1", "too costly")
    assert(issue({levels={[9]=2}}) == "0/1/1", "do not add second levels")
    assert(issue({food=129}) == "0/1/1", "save food for two workers")
    assert(issue({food=130}) == before .. "9/1/1", "amount on hand")
    assert(issue({charges={[0]=5, [9]=40}}) == (line and "0/1/9" or "0/9"), "one extra level")
    assert(issue({charges={[1]=10, [9]=40, [0]=5}}) == "0/1/1")
    assert(issue({count=3}) == "0/1/1")
    assert(issue({category="ship"}) == "0/1/1")
    assert(issue({era=ERA.stone}) == "0/1/1")
    assert(issue({dm=true}) == "0/1/1")
    if line then assert(issue({free=true}) == "0/1/1", "keep an accepted free level") end
    print("Checked cost limit, levels, free upgrades, civilian food, groups and earlier ages")
    return
end
assert(issue() == "11/1/1", "an empty slot can fund range")
assert(issue({charges={[1]=40, [9]=30}}) == "9/1/1", "avoid duplicate attack choices")
assert(issue({levels={[11]=2}}) == "9/1/1", "do not buy a second level as the fallback")
assert(issue({charges={[9]=1}}) == "9/1", "one fallback at most")
assert(issue({charges={[0]=1, [9]=30}}) == "0/9", "limit a replacement in the second slot to one level")
assert(issue({charges={[0]=1, [1]=40, [9]=30}}) == "0/1/1", "keep two priced selections")
assert(issue({charges={}}) == "0/1", "keep order without a priced improvement")
for _, cfg in ipairs({{count=minimum-1}, {category="ship"}, {category="siege"}, {dm=true}, {era=ERA.stone}}) do
    assert(issue(cfg) == "0/1/1", "unexpected change outside land troops")
end
print("Checked improvement slots, duplicate prevention, levels, force size and random draws")
