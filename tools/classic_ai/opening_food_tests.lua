-- Run from the repository root. Use the same crew ledger as construction.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local E = require("classic_lua.econ")
local R = require("classic_lua.resource")
local D = require("classic_lua.dispatch")
local S = require("classic_lua.spears")
local T = require("classic_lua.tune")
local view, memory, rm, idle, moved
local fault
ai = {}
function R.town() return 30, 40 end
function R.find_resource_unit(c) return c.food end
function R.danger_at(_, x) return x == 22 and fault == "risk" end
function R.enemy_near(x) return x == 22 and fault == "enemy" end
function R.travel_clear(_, u, _, kind, home)
    assert(home and kind == "scout")
    return u.id ~= 2 or fault ~= "path"
end
function D.home_under_attack() return fault == "alarm" end
function ai.tile() return {continent=7} end
function ai.reach() return fault ~= "water" end
function ai.unexplored(x, y, opts)
    assert(x == 30 and y == 40 and opts.grid == 4 and opts.land == 7)
    if not opts.skip then return 38, 40 end
    assert(opts.away == opts.skip[1] and opts.away[1] == 38)
    assert(#opts.skip == #moved)
    for i, pt in ipairs(opts.skip) do
        assert(pt[1] == moved[i].x and pt[2] == moved[i].y)
    end
    if fault == "known" then return end
    if fault == "far" then return 17, 40 end
    if #moved == 1 then return 22, 40 end
    return 30, #moved == 2 and 32 or 48
end
function ai.move(ids, x, y)
    if ids[1] == 2 and fault == "refused" then return "failed" end
    moved[#moved + 1] = {id=ids[1], x=x, y=y}
    return "ok"
end
local function setup(n, fail)
    fault, moved, idle = fail, {}, {}
    view = {time=2000, era=ERA.prehistoric, stock={food=0, wood=0, iron=0, gold=0, stone=0}}
    memory = {spears={}, dispatch={}, cp={}, t={personality={demand_split=true}}}
    R.begin_step(view)
    rm = R.state(memory)
    for i=1,n do idle[i] = {id=i, x=30, y=40, action="idle"} end
end
local function check(expect)
    local before = #idle
    S.home(view, memory, {}, {}, idle)
    assert(#moved == expect and #idle == before - expect, fault)
    for i=2,expect do assert(not D.can_join(moved[i].id, "build")) end
end
setup(7)
check(4)
view.time, moved = 16000, {}
check(1)
setup(3)
check(2)
setup(2)
check(1)
for _, reason in ipairs({"risk", "enemy", "path", "water", "far", "known", "refused"}) do
    setup(5, reason)
    check(1)
    assert(idle[1].id == 2 and idle[1].action == "idle" and D.can_join(2, "build"))
end
setup(5, "alarm")
check(0)
setup(5)
D.claim_crew({2}, "build")
check(1)
setup(5)
idle[2].action = "explore"
check(1)
setup(5)
rm.centres = {{active=true, food={type=T.C.forage_bush}}}
check(1)
setup(5)
rm.lists.food = {77}
check(1)

-- The first demand forecast and assignment must be due together.
package.loaded["classic_lua.ferry"] = {step=function() end}
function R.refresh_resources() end
function R.refresh_lists() return {} end
function R.local_hunts() return false end
function ai.units() return {} end
setup(0)
view.time = 0
E.update(view, memory)
assert(rm.next_assign == 1500 and rm.next_wanted == 1500)
view.time = 1400
E.update(view, memory)
view.time, view.demand = 2102, {view.stock, view.stock, view.stock}
E.update(view, memory)
assert(rm.next_assign == 10000 and rm.next_wanted == 5000 and rm.next_check == 15000)
setup(0)
view.time, memory.spears = 0, nil
E.update(view, memory)
assert(rm.next_assign == 10000 and rm.next_wanted == 5000)
-- Island towns can reach the dock on the same food-first opening.
-- They keep their independent hiring rules and their own ferry jobs.
do
    local U = require("classic_lua.units")
    local capitals, tech = 1, true
    R.of_type = function(class)
        assert(class == T.C.capitol)
        return capitals > 0 and {11} or {}
    end
    U.class_tech = function(_, class)
        assert(class == "inf02_spearman")
        return tech and {} or nil
    end
    local function start(t, era, wood)
        t.era_end = t.era_end or ERA.bronze
        t.personality = t.personality or {demand_split=true}
        local m = {t=t}
        S.start({era=era or ERA.prehistoric, stock={wood=wood or 750}}, m)
        return m
    end
    local island = start({island=true})
    assert(island.spears.mixed and not U.hire_for_jobs(island))
    assert(not start({island=true}, ERA.prehistoric, 400).spears.mixed)
    assert(start({}).spears.mixed and U.hire_for_jobs(start({})))
    assert(not start({island=true}, ERA.stone).spears)
    assert(not start({island=true, era_end=ERA.prehistoric}).spears)
    assert(not start({island=true, deathmatch=true}).spears)
    assert(not start({island=true, planets=true}).spears)
    assert(not start({island=true, personality={demand_split=false}}).spears)
    capitals = 0
    assert(not start({island=true}).spears)
    capitals, tech = 1, false
    assert(not start({island=true}).spears)
end
print("Classic opening search and assignment schedule passed")
