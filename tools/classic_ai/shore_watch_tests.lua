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
local moves, accept, visible = {}, false, true
R.unit = function(id) return units[id] end
R.travel_clear = function(m, u, site, kind, inspect)
    assert(m == memory and kind == "return" and inspect and site.x == 10 and site.y == 20)
    return u.id ~= 8
end
ai = {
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
review()
assert(#moves == 1 and not rm.ashore and not rm.shore_after, "partial receipt cannot identify the moved workers")
accept = true
review()
assert(moves[#moves] == "1,9,10,11" and rm.shore_after == 52000)
for id=1,12 do
    local recalled = id == 1 or id >= 9 and id <= 11
    assert(rm.ashore[id] == (recalled and 220000 or nil))
end
local n = #moves
view.time = 48000
review()
assert(#moves == n)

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
view.time = 224000
R.begin_step(view)
review()
assert(moves[#moves]=="2,9,10,11" and not rm.ashore[1])
units[1].target, units[2].target = nil, nil
print("Classic coastal wood crew checks passed")
