-- Run from the repository root with Lua 5.4. Drive the normal home
-- assignments so a rejected scout still has the worker available.
local modules = {
    ["lib.era"] = dofile("data/ai/lib/era.lua"),
    ["classic_lua.units"] = {},
}
local ai, flags, target, moves = {}, {}, 16, 0
local env = setmetatable({
    require = function(name) return assert(modules[name], name) end,
    ai = ai, print = function() end,
}, {__index = _G})
local function module(name)
    local m = assert(loadfile("data/ai/classic_lua/" .. name .. ".lua", "t", env))()
    modules["classic_lua." .. name] = m
    return m
end
local T = module("tune")
local R = module("resource")
local S = module("spears")
modules["classic_lua.dispatch"] = {home_under_attack = function() return flags.alarm end}
function R.find_mines(_, _, n, near)
    assert(n == 1 and near)
    return flags.herd and {101} or {}
end
function R.find_resource_unit(c, kind)
    assert(c.active and kind == "food")
    return {type = T.C.forage_bush}
end
function R.danger_at() return flags.danger end
function R.enemy_near() return flags.enemy end
function R.town() return 30, 40 end
function R.travel_clear(_, who, to, kind, home)
    assert(who.id == 5 and to.x == 30 + target and to.y == 40 and kind == "scout" and home)
    return not flags.blocked
end
function R.touch(id) assert(id == 5) end
function ai.tile() return {continent = 7} end
function ai.unexplored(x, y, opts)
    assert(x == 30 and y == 40 and opts.land == 7 and opts.grid == 4)
    return x + target, y
end
function ai.move(ids, x, y)
    assert(#ids == 1 and ids[1] == 5 and x == 30 + target and y == 40)
    if flags.rejected then return "failed" end
    moves = moves + 1
    return "ok"
end

local m, rm
local function reset()
    m = {spears = {}, dispatch = {}}
    rm = R.state(m)
    rm.centres = {{active = true}, {active = true}, {active = false}}
end
local function check(time, food, wood, expect, busy)
    rm.lists.food = {}
    for i = 1, food do rm.lists.food[i] = 100 + i end
    local u = {id = 5, x = 29, y = 40, action = "idle"}
    local idle = busy and {} or {u}
    local before = moves
    S.home({time = time, stock = {wood = wood}}, m, {5}, {[5] = u}, idle)
    assert(moves == before + (expect and 1 or 0), time)
    assert(#idle == ((expect or busy) and 0 or 1) and u.action == (expect and "move" or "idle"))
end

reset()
target = 12
rm.centres = {}
check(479999, 0, 0, true)
assert(not m.spears.food_searches)
target = 16
check(480000, 11, 400, false, true)
check(659999, 12, 400, false)
check(660000, 11, 400, false)
check(660001, 12, 400, true)
check(705000, 12, 400, false)
check(705001, 12, 400, true)
check(750001, 12, 400, false)
assert(m.spears.food_searches == 2)

for _, interrupted in ipairs({{12, 399}, {13, 400}}) do
    reset()
    check(480000, 12, 400, false)
    check(600000, interrupted[1], interrupted[2], false)
    check(610000, 12, 400, false)
    check(789999, 12, 400, false)
    check(790000, 12, 400, true)
    check(900000, 12, 400, false)
end

reset()
check(480000, 12, 400, false)
rm.centres[3].active = true
check(660000, 12, 400, false)
rm.centres[3].active = false
target = 17
check(660001, 12, 400, false)
target = 16
for i, flag in ipairs({"herd", "alarm", "danger", "enemy", "blocked", "rejected"}) do
    flags[flag] = true
    check(660001 + i, 12, 400, false)
    flags[flag] = nil
end
assert(not m.spears.food_searches and not m.spears.next_scout)
check(660010, 12, 400, true)
print("Classic delayed food scouting checks passed")
