-- Run from the repository root. Exercise the real town and research passes
-- through loss of every producer, rebuilding, payment, and producer loss after payment.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local U = require("classic_lua.units")
local R = require("classic_lua.resource")
local B = require("classic_lua.build")
local RS = require("classic_lua.research")
local Civ = require("classic_lua.civ")
local P = require("classic_lua.purchasing")
local C = T.C
local town, affordable, bills, paid, notices, timers, allowed, interrupted
local view, memory, civ, rs
local function pass() end
local function producer(class)
    return town == class and {40} or {}
end

ai = {
    players=function() return {} end,
    tech_allowed=function(id)
        assert(id == 3)
        return allowed
    end,
    epoch=function(id)
        assert(id == 3)
        return {id=3, cost={gold=1320}, required_sol=0, current_sol=0, available=true}
    end,
    research=function(id, advance)
        assert(id == 40 and advance == 3 and town and affordable and allowed)
        allowed = false
        paid = paid + 1
        return "ok"
    end,
}
local output = print
function print(message)
    if message:find("classic_lua epoch.advance ", 1, true) then notices = notices + 1 end
    if message:find("classic_lua epoch.interrupted ", 1, true) then interrupted = interrupted + 1 end
end
function T.cheat() return false end
function T.tower_class() return nil end
function T.random(lo) timers = timers + 1 return lo end
function T.epoch_frequency_modifier_k() return 1000 end
function P.add_costs(_, cost, count)
    assert(cost.gold == 1320 and count == 1)
    bills = bills + 1
end
R.of_type, R.touch = producer, pass
function R.unit(id)
    assert(id == 40 and town)
    return {id=40, type=town, built=true, action="idle", queue=0}
end
function U.tree() return {byId={}} end
function U.count(class) return #producer(class) end
function P.can_afford() return affordable end
function B.has_later_requests() return true end
P.train_units, P.drop_units, P.construct, P.drop_buildings = pass, pass, pass, pass
require("classic_lua.econ").update = pass
require("classic_lua.walls").update = pass

local function reset()
    town, affordable, bills, paid, notices, timers = nil, false, 0, 0, 0, 0
    allowed, interrupted = true, 0
    view = {epoch=2, era=ERA.copper, time=100000}
    memory = {t={epoch_end=4, epoch_count=5, personality={epoch_pressure_start_k=1000},
                 behavior={epoch_frequency_min=1, epoch_frequency_max=2}}}
    civ, rs = Civ.state(memory), RS.state(memory)
    civ.first_done, civ.schedule_advance = true, false
    civ.next_repair, civ.next_fortress, civ.next_garrison = math.huge, math.huge, math.huge
    rs.started, rs.next_time, rs.epoch = true, math.huge, 2
end
local function step()
    view.time = view.time + 1026
    civ.last_count_check = view.time
    P.prepare_age(view, memory, {})
    P.research(view, memory)
    P.upkeep(view, memory)
end

reset()
-- An order with no producer cannot reserve resources or announce a start.
for _ = 1, 4 do step() end
assert(not civ.advancing and not rs.pending and notices == 0 and timers == 0 and bills == 0)
town = C.town_center
step()
assert(civ.advancing and rs.pending == 3 and notices == 1 and bills == 1)
-- Losing all producers while still saving must keep exactly one request.
town = nil
for _ = 1, 80 do step() end
assert(notices == 1 and timers == 0 and #rs.ids[3] == 1 and bills == 1)
-- A save made with the old flags can still contain the unpaid request.
civ.advancing = false
town = C.capitol
step()
assert(civ.advancing and #rs.ids[3] == 1 and bills == 1 and notices == 1)
affordable = true
step()
step()
assert(not rs.pending and #rs.ids[3] == 0 and paid == 1 and civ.advancing)
Civ.epoch_reached(view, memory)
assert(not civ.advancing and civ.schedule_advance)

-- Once a producer has accepted the order, the Lua queue no longer owns it.
-- Losing the producer before completion must still allow another attempt.
reset()
town, affordable = C.capitol, true
step()
step()
assert(paid == 1 and not rs.pending)
town = nil
allowed = true
step()
assert(civ.schedule_advance and not civ.advancing)
for _ = 1, 75 do step() end
assert(not civ.advancing and timers == 1 and notices == 1)
town = C.town_center
step()
step()
assert(civ.advancing and notices == 2 and bills == 2 and paid == 2)

-- A Capitol still stands after the town researching Bronze is lost.
-- The live technology flag distinguishes the interrupted order from a
-- paid one without requiring a building ID in the save.
reset()
town, affordable = C.town_center, true
step()
step()
assert(paid == 1 and not allowed and not rs.pending)
for _ = 1, 20 do step() end
assert(civ.advancing and notices == 1 and bills == 1 and interrupted == 0)
town, affordable, allowed = C.capitol, false, true
for _ = 1, 80 do step() end
assert(interrupted == 1 and notices == 2 and bills == 2 and paid == 1)
assert(civ.advancing and rs.pending == 3 and #rs.ids[3] == 1)
affordable = true
for _ = 1, 20 do step() end
assert(interrupted == 1 and notices == 2 and bills == 2 and paid == 2)
assert(civ.advancing and not allowed and not rs.pending)
Civ.epoch_reached(view, memory)
assert(not civ.advancing and civ.schedule_advance)

-- Permission alone can reopen after garrisoning a town. A paid
-- advance on a surviving producer still owns the order.
local unit_before = R.unit
for _, queue in ipairs({false, true}) do
    reset()
    town, affordable = C.town_center, true
    step()
    P.request_research(view, memory, 3)
    assert(#rs.ids[3] == 1 and bills == 1)
    step()
    assert(paid == 1 and not rs.pending)
    town, affordable, allowed = C.capitol, false, true
    function R.unit(id)
        local u = unit_before(id)
        u.action = "production"
        u.producing, u.queued = queue and 17 or 3, queue and {17, 3} or {}
        return u
    end
    for _ = 1, 35 do step() end
    assert(civ.advancing and notices == 1 and bills == 1 and interrupted == 0 and not rs.pending)
    R.unit = unit_before
    step()
    assert(civ.advancing and notices == 2 and bills == 2 and interrupted == 1 and rs.pending == 3)
end

-- Load a save with a completed age still blocking the pending one.
-- The next age has accumulated thousands of copies ahead of two
-- ordinary technologies. Remove only costs for redundant requests.
reset()
local old_epoch = ai.epoch
function ai.epoch(id)
    if id == 2 then return {id=2, cost={food=500}} end
    return old_epoch(id)
end
rs.pending, rs.ids[2] = 2, {2, 65}
for i = 1, 2547 do rs.ids[3][i] = 3 end
rs.ids[3][2548], rs.ids[3][2549] = 71, 72
local need = R.state(memory).needs
need.food, need.gold = 524, 2547 * 1320 + 43
town = C.capitol
for _ = 1, 50 do P.prepare_age(view, memory, {}) end
assert(civ.advancing and rs.pending == 3 and interrupted == 0 and bills == 0)
assert(#rs.ids[2] == 1 and rs.ids[2][1] == 65 and #rs.ids[3] == 3)
assert(rs.ids[3][1] == 3 and rs.ids[3][2] == 71 and rs.ids[3][3] == 72)
assert(need.food == 24 and need.gold == 1363)
rs.ids[3][1], rs.ids[3][2] = 3, 3
need.gold = need.gold + 1320
P.prepare_age(view, memory, {})
assert(rs.pending == 3 and #rs.ids[3] == 2 and rs.ids[3][2] == 72 and need.gold == 1363)
ai.epoch = old_epoch

-- A town may have non-citizens in its queue. A cancel receipt only
-- acknowledges the selection. Restore exactly the citizens removed.
reset()
town, affordable = C.capitol, true
local queued, attempts, restored = {17, 28, 17}, 0, 0
function R.unit(id)
    assert(id == 40)
    return {id=id, type=town, built=true, action="production", producing=17,
        queue=1+#queued, queued={table.unpack(queued)}}
end
function U.class_tech(_, name)
    assert(name == C.citizen)
    return {id=17}
end
function ai.cancel(id, name)
    assert(id == 40 and name == C.citizen and paid == 0)
    attempts = attempts + 1
    if attempts == 1 then table.remove(queued, 1) end
    return "ok", nil, 1
end
function ai.train(id, name, count)
    assert(id == 40 and name == C.citizen and paid == 1)
    restored = restored + count
    return "ok", nil, count
end
step()
step()
assert(attempts == 2 and restored == 1 and paid == 1 and queued[1] == 28)

-- Only the site of the paid order changes. Try the other class too.
local function choose(hp, attacked, other, expected, same_class)
    reset()
    town, affordable = C.town_center, true
    memory.town_x, memory.town_y = 9, 9
    function R.of_type(class)
        if class == town then return same_class and {40,41} or {40} end
        if class == C.capitol and not same_class then return {41} end
        return {}
    end
    function R.unit(id)
        assert(id == 40 or id == 41)
        if id == 40 then
            return {id=id, type=town, action="idle", queue=0, built=true,
                x=62, y=31, hp=hp, hp_max=4000}
        end
        return {id=id, type=same_class and town or C.capitol, built=other ~= "building",
            action=other == "busy" and "production" or "idle", queue=0,
            x=other == "outside" and 55 or 10, y=10, hp=other == "damaged" and 3800 or 4000, hp_max=4000}
    end
    function R.enemy_near(x)
        if x == 62 then return attacked end
        return other == "unsafe"
    end
    function ai.research(id, advance)
        assert(id == expected and advance == 3 and allowed)
        allowed, paid = false, paid + 1
        return "ok"
    end
    step()
    step()
    assert(notices == 1 and bills == 1 and paid == 1 and civ.advancing)
end
choose(1955, true, "safe", 41)
choose(1955, true, "safe", 41, true)
choose(4000, true, "safe", 40)
choose(1955, false, "safe", 40)
for _, other in ipairs({"building", "busy", "outside", "damaged", "unsafe"}) do
    choose(1955, true, other, 40)
end
output("Classic epoch requests survived producer loss, rebuilding, a mixed queue and exposed towns")
