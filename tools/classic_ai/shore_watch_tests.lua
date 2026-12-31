-- Use the normal militia review, dispatch receipt and idle assignment.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local M = require("classic_lua.militia")
local E = require("classic_lua.econ")
local function helper(f, key)
    for i = 1, math.huge do
        local name, fn = debug.getupvalue(f, i)
        assert(name, key)
        if name == key then return fn end
    end
end
local assign = helper(helper(E.update, "assign_gatherers"), "assign_idle_gatherers")
local view = {time=40000, era=ERA.bronze, town_x=10, town_y=20, stock={wood=1250}}
local memory = {t={personality={naval_flee=true}}, dispatch={}}
local rm = R.state(memory)
rm.wanted.wood = 4
local people, units = {}, {}
local ship = {id=99, x=40, y=20, range=850, attack=65}
units[99] = ship
for id=1,12 do
    rm.lists.wood[id] = id
    people[id] = id
    units[id] = {id=id, x=30, y=20, held="lua", hp=65, action="gather", gathers="wood"}
end
units[2].gathers, units[3].action, units[4].inside = "gold", "move", 31
units[5].held, units[6].x, units[7].x, units[8].x = "engine", 24, 28, 29
-- The original withdrawal cases have no other drop site.
R.drops = function() return {} end
local gather = R.send_to_gather
local moves, accept, visible = {}, false, true
R.unit = function(id) return units[id] end
R.travel_clear = function(m, u, site, kind, inspect)
    assert(m == memory and kind == "return" and inspect and site.x == 10 and site.y == 20)
    return u.id ~= 8
end
ai = {
    shore = function() end,
    damage = function(_, name)
        assert(name == "citizen")
        return 100
    end,
    seen = function(q)
        assert(q.enemy and q.armed and q.category == "ship" and q.near[3] == 48)
        return visible and {99} or {}
    end,
    units = function(q)
        assert(q.category == "citizen")
        return people
    end,
    reach = function(x) return x ~= 28 end,
    move = function(ids, x, y, opts)
        assert(x == 10 and y == 20 and opts.forced)
        moves[#moves+1] = table.concat(ids, ",")
        return "ok", "none", accept and #ids or #ids-1
    end,
}
local function review() M.flee(view, memory) end

view.era = ERA.copper
review()
view.era, view.stock.wood = ERA.bronze, 1249
review()
view.stock.wood, rm.wanted.wood = 1250, 5
review()
rm.wanted.wood, memory.t.island = 4, true
review()
memory.t.island, memory.t.personality.naval_flee = nil, false
review()
memory.t.personality.naval_flee, visible = true, false
review()
visible, ship.attack = true, 64
review()
ship.attack, ship.range = 65, 849
review()
ship.range, view.town_x = 850, 32
review()
view.town_x = 10
assert(#moves == 0 and not rm.ashore)
-- Two ships can threaten several members of the same crew. A blocked
-- trip home is the same for each overlap, including a failed safety check.
do
    local seen, reach, clear = ai.seen, ai.reach, R.travel_clear
    local paths, risks = 0, {}
    units[98] = {id=98, x=39, y=20, range=850, attack=65}
    ai.seen = function() return {98, 99} end
    ai.reach = function(x)
        paths = paths + 1
        return x ~= 28
    end
    R.travel_clear = function(_, u)
        assert(not risks[u.id], "checked the same blocked return twice")
        risks[u.id] = true
        return false
    end
    review()
    assert(paths == 7 and risks[1] and risks[8] and risks[12] and not risks[7])
    assert(#moves == 0 and not rm.ashore and not rm.shore_next)
    ai.seen, ai.reach, R.travel_clear = seen, reach, clear
    units[98] = nil
end
-- A fresh review must retry the route and handle the partial result.
review()
assert(#moves == 1 and not rm.ashore and not rm.shore_after, "partial receipt cannot identify the moved workers")
accept = true
review()
assert(moves[#moves] == "1,9,10,11" and rm.shore_after == 52000 and rm.shore_next == 44000)
for id=1,12 do
    local recalled = id == 1 or id >= 9 and id <= 11
    assert(rm.ashore[id] == (recalled and 220000 or nil))
end
local n = #moves
view.time = 44000
review()
assert(#moves == n, "no extra trip home on an early review")
assert(rm.ashore[1] == 220000 and not rm.ashore[12])
view.time = 48000
review()
assert(#moves == n, "a missing tree cannot trigger a second withdrawal")
-- Use a fresh, unexposed worker for the job assignment below.
units[12].x = 24

-- Other jobs are still available, including unfilled wood jobs.
local jobs, metal = {}, false
R.find_forest_target = function() return {kind="wood"} end
R.find_resource_target = function(_, _, kind)
    if metal and kind == "iron" then return {kind=kind} end
end
R.send_to_gather = function(_, id, item)
    jobs[id] = item.kind
    return true
end
local function place()
    jobs = {}
    assign(view, memory, {units[1], units[12]})
end
place()
assert(not jobs[1] and jobs[12]=="wood")
metal = true
place()
assert(jobs[1]=="iron")
metal, view.stock.wood = false, 1249
place()
assert(jobs[1]=="wood")
view.stock.wood, rm.wanted.wood = 1250, 13
place()
assert(jobs[1]=="wood")
rm.wanted.wood, view.time = 4, 220000
place()
assert(not rm.ashore and jobs[1]=="wood")

-- A full wood crew with deep reserves can skip surplus trips. Keep
-- actual demand, all other jobs and the original openings intact.
local p = memory.t.personality
memory.spears, p.demand_split, p.wood_slots = {}, true, 12
view.stock.wood = 10000
place()
assert(not next(jobs))
metal = true
place()
assert(jobs[1]=="iron" and jobs[12]=="iron")
metal, rm.wanted.wood = false, 13
place()
assert(jobs[1]=="wood")
rm.wanted.wood, p.wood_slots = 4, 15
place()
assert(jobs[1]=="wood")
p.wood_slots, view.stock.wood = 12, 9999
place()
assert(jobs[1]=="wood")
view.stock.wood, view.era = 10000, ERA.copper
place()
assert(jobs[1]=="wood")
view.era, memory.t.island = ERA.bronze, true
place()
assert(jobs[1]=="wood")
memory.spears, p.demand_split, p.wood_slots, memory.t.island = nil, nil, nil, nil
view.stock.wood = 1250


-- Use a real gather receipt for each inland job. Other citizens can
-- still take the group order home if the stand fills or dispatch objects.
R.send_to_gather = gather
memory.town_x, memory.town_y = 10, 20
memory.t.behavior = {mining_limit=6}
local checking, accepted, scans, blocked, budget = ai.seen, {}, 0, nil, 10
local old_tree, safe = 300, 310
R.drops = function(food)
    assert(not food)
    return {{x=10, y=20, built=true}}
end
R.danger_at = function(_, x) return x == 16 end
R.travel_clear = function(_, u, site, kind, inspect)
    assert(inspect)
    if kind == "return" then return u.id ~= 8 end
    assert(kind == "gather" and site.id == safe)
    return blocked ~= u.id
end
ai.seen = function(q)
    if q.category == "ship" then return checking(q) end
    assert(q.armed and q.enemy and q.limit == 1)
    return q.near[1] == 14 and {133} or {}
end
ai.resources = function(q)
    assert(q.kind=="wood")
    scans = scans + 1
    return {301,302,303,304,305,safe}
end
for i,x in ipairs({13,14,15,16,12,11}) do
    local id = i==6 and safe or i+300
    units[id] = {id=id, x=x, y=20, kind="wood"}
end
rm.tree_losses = {[303]={avoid=700000}}
ai.used = function() return budget, 1000 end
ai.shore = function(x,y,opts)
    assert(not opts.sea and y==20)
    if x==30 then assert(opts.max==9) return x+1,y end
    assert(opts.max==2)
    if x==13 then return x+2,y end
end
ai.gatherers = function(include_workers)
    assert(include_workers)
    return {[old_tree]=4,[305]=6,[safe]=4}, {[1]=old_tree,[9]=old_tree,[10]=old_tree,[11]=old_tree}
end
ai.gather = function(ids, dest)
    assert(#ids==1 and dest==safe)
    if ids[1]==9 then return "busy", "guard", 0 end
    accepted[#accepted+1] = ids[1]
    return "ok", "none", 1
end
local function again(ms)
    view.time = ms
    R.begin_step(view)
    review()
end
blocked = 10
again(224000)
assert(table.concat(accepted,",")=="1,11" and moves[#moves]=="9,10")
assert(rm.shore_after==236000 and rm.shore_next==228000 and scans==1)
assert(rm.cutting[1].tree==safe and rm.cutting[11].tree==safe and not rm.cutting[9])
assert(R.gatherers(safe)==6 and R.gatherers(old_tree)==0)
local prior = #moves
units[12].x = 30
again(228000)
assert(#moves==prior and scans==2 and accepted[3]==12)
assert(rm.shore_after==236000 and rm.ashore[12]==408000)
again(232000)
assert(#moves==prior and #accepted==3 and scans==2)
-- A late inland job must not delay the ordinary escape. Real checks
-- can land a fraction of a second after the four-second boundary.
units[6].x = 30
again(232920)
assert(#moves==prior and scans==3 and accepted[4]==6)
assert(rm.shore_next==236000 and rm.shore_after==236000)
units[6].x, units[12].x, accepted[3], accepted[4] = 24, 24, nil, nil
again(236000)
assert(#moves==prior+1 and moves[#moves]=="1,9,10,11" and #accepted==2)
budget, blocked = 800, nil
again(440000)
assert(#moves==prior+2 and scans==3 and #accepted==2)

-- An inland order must survive the next economy review. A different
-- cutter can still fill a shortage. The delay ends at exactly 30 s.
local rebalance = helper(helper(E.update, "assign_gatherers"), "rebalance")
local function release(now, crossing)
    local m = {t={personality={moves_per_cycle=1}}}
    local state = R.state(m)
    state.ashore = {[4]=180100}
    if crossing then state.ashore[3] = 180100 end
    state.lists.wood = {3, 4}
    state.wanted.iron = 1
    local stopped = {}
    ai.stop = function(ids) stopped[#stopped+1] = ids[1]; return "ok", "none", 1 end
    rebalance({time=now}, m, {[3]={action="gather"}, [4]={action="gather"}})
    return table.concat(stopped,",")
end
assert(release(30099)=="3")
assert(release(30099,true)=="")
assert(release(30100)=="4")
-- A worker already travelling to a full, safe tree occupies a slot.
-- Keep that order without reissuing it or taking another place.
budget = 10
units[1].target = safe
ai.gatherers = function()
    return {[old_tree]=3,[305]=6,[safe]=6}, {[1]=safe,[9]=old_tree,[10]=old_tree,[11]=old_tree}
end
again(624000)
assert(#accepted==2 and moves[#moves]=="9,10,11" and rm.ashore[1]==804000)
assert(R.gatherers(safe)==6)
units[1].target, budget = nil, 800

-- Workers may still carry the last resource. Treat the target as
-- authoritative both ways. A fresh order can also have no cargo.
units[70] = {id=70, kind="wood"}
units[71] = {id=71, kind="iron"}
units[72] = {id=72, type=require("classic_lua.tune").C.farm}
local function job(target, carry)
    return R.gather_kind({action="gather", target=target, gathers=carry})
end
assert(job(70, "iron")=="wood" and job(70)=="wood")
assert(job(71, "wood")=="iron" and job(72, "wood")=="food")
assert(job(73, "iron")=="iron" and job(nil, "wood")=="wood")
assert(not R.gather_kind({action="move", target=70, gathers="wood"}))
units[1].target, units[2].target = 71, 70
rm.ashore = nil
view.time = 640000
R.begin_step(view)
review()
assert(moves[#moves]=="2,9,10,11" and not rm.ashore[1])
units[1].target, units[2].target = nil, nil

-- The tree is beyond range, but a straight walk west would stay
-- alongside a ship to the south. Avoid giving that gather order.
ship.x, ship.y, budget = 30, 30, 10
rm.tree_losses[303].avoid = 900000
ai.gatherers = function() return {[safe]=4, [305]=6, [old_tree]=4}, {[1]=old_tree} end
local attempts = #moves
again(848000)
assert(#accepted==2 and #moves==attempts+1 and moves[#moves]=="1,9,10,11")
print("Classic coastal wood crew checks passed")
