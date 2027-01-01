-- A home alarm can pull a small group of cutters away from a land raid.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local D = require("classic_lua.dispatch")
local M = require("classic_lua.militia")

local view = {time=40000, era=ERA.copper, town_x=10, town_y=20, stock={wood=200}}
local state = {time=view.time, logs={}}
local memory = {t={personality={}}, dispatch=state, town_x=10, town_y=20}
local rm = R.state(memory)
local units, people, raiders = {}, {}, {}
for id=1,10 do
    people[id], rm.lists.wood[id] = id, id
    units[id] = {id=id, x=28, y=20, held="lua", hp=65, action="gather", gathers="wood"}
end
units[2].gathers, units[3].inside, units[4].held = "gold", 71, "engine"
for i=1,8 do
    raiders[i] = i+20
    units[i+20] = {x=i <= 4 and 34 or 35, y=20, range=400}
end
local guards, moves, trees = {}, {}, {}
local pass, accept, connected = true, true, true
R.unit = function(id) return units[id] end
R.travel_clear = function(m, u, site, kind, inspect)
    assert(m == memory and kind == "return" and inspect)
    return pass
end
ai = {
    seen=function(q)
        assert(q.enemy and q.armed)
        if not q.category then return {} end
        assert(q.category == "soldier" and (q.near[3] == 11 or q.near[3] == 32))
        return raiders
    end,
    units=function(q)
        if q.category == "soldier" then return guards end
        assert(q.category == "citizen" and q.near[3] == 4)
        return people
    end,
    resources=function(q)
        assert(q.kind == "wood")
        return trees
    end,
    get=function(ids)
        assert(ids == trees and #ids == 3)
        return {x={26,26,26}, y={19,20,21}}
    end,
    tile=function() return {continent=1} end,
    reach=function() return connected end,
    move=function(ids, x, y, opts)
        assert(opts.forced)
        moves[#moves+1] = {x=x,y=y,ids=table.concat(ids,",")}
        return "ok", "none", accept and #ids or #ids-1
    end,
}

local function review()
    R.begin_step(view)
    M.flee(view, memory)
end

review()
state.alert = view.time + 1000000
view.era = ERA.stone
review()
view.era, memory.t.deathmatch = ERA.copper, true
review()
memory.t.deathmatch, raiders[8] = false, nil
review()
raiders[8], units[24].x = 28, 35
review()
units[24].x, guards = 34, {31,32}
review()
guards, pass = {31}, false
review()
pass, connected = true, false
review()
connected, view.town_x = true, 22
review()
view.town_x = 10
assert(#moves == 0)

-- Only a complete receipt closes the stand and spends the recall.
accept = false
review()
assert(#moves == 1 and D.can_recall_cutters(memory) and not state.wood_return)
accept = true
review()
assert(#moves == 2 and moves[2].ids == "1,5,6,7,8,9,10")
assert(moves[2].x == 10 and moves[2].y == 20 and not D.can_recall_cutters(memory))
review()
assert(#moves == 2)
local site = {kind="wood", x=18, y=20}
local ok, why = D.worker_ready(memory, units[5], site, "gather")
assert(not ok and why == "wood")
assert(D.worker_ready(memory, units[5], {kind="wood", x=17, y=20}, "gather"))
assert(D.worker_ready(memory, units[5], {kind="gold", x=18, y=20}, "gather"))
assert(D.worker_ready(memory, units[5], site, "return"))
state.time = view.time + 29999
assert(not D.worker_ready(memory, units[5], site, "gather"))
state.time = view.time + 30000
assert(D.worker_ready(memory, units[5], site, "gather"))
state.time = view.time + 299999
assert(not D.can_recall_cutters(memory))

-- A solid woodline blocks the direct path. Step away on this side,
-- leaving workers from the edge of the stand alone.
view.time = view.time + 300000
state.time, trees, units[5].y = view.time, {71,72,73}, 23
assert(D.can_recall_cutters(memory))
review()
assert(#moves == 3 and moves[3].ids == "1,6,7,8,9,10")
assert(moves[3].x == 27 and math.abs(moves[3].y - 20) == 1)
assert(not D.can_recall_cutters(memory))

-- The seventh cutter is one step farther from the archers
-- than the rest. Threat is checked separately for each extra.
view.time = view.time + 300000
state.time, trees, units[5].y, units[10].x = view.time, {}, 20, 27
review()
assert(#moves == 4 and moves[4].ids == "1,5,6,7,8,9")
for id=11,18 do
    people[id], rm.lists.wood[id] = id, id
    units[id] = {id=id, x=28, y=20, held="lua", hp=65, action="gather", gathers="wood"}
end
-- A different job, a distant worker and the thirteenth
-- exposed worker all stay at work.
units[11].gathers, units[12].x = "iron", 33
units[10].x = 28
view.time = view.time + 300000
state.time = view.time
review()
assert(#moves == 5 and moves[5].ids == "1,5,6,7,8,9,10,13,14,15,16,17")
assert(not D.can_recall_cutters(memory))
view.time = view.time + 300000
state.time, trees = view.time, {71,72,73}
state.alert = view.time + 30000
review()
assert(#moves == 6 and moves[6].ids == "1,5,6,7,8,9")
print("land crew tests passed")
