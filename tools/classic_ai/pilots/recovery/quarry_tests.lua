-- Run from the repository root with the quarry and arc overlay directories.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = dofile(assert(arg[1]) .. "/resource.lua")
package.loaded["classic_lua.resource"] = R
local U = require("classic_lua.units")
local function load_survey(folder)
    local step = dofile(folder .. "/explore.lua").step
    for i = 1, math.huge do
        local name, fn = debug.getupvalue(step, i)
        assert(name, "missing survey function")
        if name == "survey" then return fn end
    end
end
local quarry, arc = load_survey(arg[1]), load_survey(assert(arg[2]))
local view, explorer = {era=ERA.copper}, {x=32, y=50, type="dog"}
local active = {u={1, 2, 3, 4, 5, 6}, active=true}
local rm = {centres={active, {u={7}, active=false}}, lists={iron={}, gold={}}, needs={iron=1, gold=0}}
local memory = {rm=rm}
local mines = {
    {x=58, y=50, kind="iron", amount=17},
    {x=46, y=50, kind="iron", amount=30},
    {x=90, y=50, kind="iron", amount=5},
    {x=91, y=50, kind="iron", amount=999},
    {x=64, y=50, kind="gold", amount=999},
    {x=61, y=50, kind="wood", amount=30},
    {x=62, y=50, kind="iron", amount=99},
}
local assigned = {[1]=6, [2]=4, [3]=1}
local danger, enemy, tower, blocked, island
local goals = {56, 32, 40, 72, 80}
local function reserve()
    return R.metal_jobs(memory, 50, 50)
end
function R.unit(i) return assert(mines[i]) end
function R.town() return 50, 50 end
function R.tower_risk(_, _, mine) return mine.x == tower, "tower" end
function R.danger_at(_, x) return x == danger end
function R.enemy_near(x) return x == enemy end
function T.b(_, k) assert(k == "mining_limit") return 6 end
function U.hire_for_jobs() return true end
ai = {}
function ai.reach(_, _, x) return x ~= blocked end
function ai.gatherers() return assigned end
function ai.class() return {domain="land"} end
function ai.tile(x) return {continent=x == island and 2 or 1} end
function ai.unexplored(x, y, options)
    assert(x == 50 and y == 50 and options.grid == 8 and options.land == 1)
    for _, a in ipairs(goals) do
        local used = false
        for _, point in ipairs(options.skip) do
            if point[1] == a then used = true end
        end
        if not used then return a, 50 end
    end
end
local moved, refused
function ai.move(ids, x, y, options)
    assert(#ids == 1 and ids[1] == 33 and y == 50 and options.forced)
    moved = x
    return refused and "no" or "ok"
end
local function check(which, expected, previous)
    local ex = {last_goal=previous}
    moved = nil
    assert(which(view, memory, ex, 33, explorer) == (expected ~= nil))
    if expected then
        assert(moved == expected and ex.last_goal[1] == expected)
    else
        assert(ex.last_goal == previous and (refused or not moved))
    end
end

assert(reserve().iron == 18 and reserve().gold == 6)
check(quarry, nil)
danger = 46
assert(reserve().iron == 16)  -- Keep the four workers with jobs.
check(quarry, 56)
enemy = 56
check(quarry, 32)
danger, enemy, blocked = nil, nil, 90
assert(reserve().iron == 13)
blocked, tower = nil, 90
assert(reserve().iron == 13)
tower = nil
mines[3].amount = 0
assert(reserve().iron == 12)
for i = 1, 18 do rm.lists.iron[i] = i end
check(quarry, nil)
rm.needs.gold = 1
check(quarry, 56)
island = 32
check(quarry, nil)
island = nil
check(arc, 40)
check(arc, 32, {40, 50})
danger, enemy = 40, 32
check(arc, 56)
check(arc, 72, {56, 50})
goals = {91}
check(arc, nil)
check(quarry, nil)
goals, refused = {56}, true
check(arc, nil)
check(quarry, nil)
print("Verified job counts, staffed and blocked mines, route choices and refused surveys")
