-- A guard search can span several turns and still reach the gate.
package.path = "data/ai/?.lua;" .. package.path
local R = require("classic_lua.resource")
local B = require("classic_lua.build")
local T = require("classic_lua.tune")
local ERA = require("lib.era")

local view = {era=ERA.copper, time=10000, town_x=5, town_y=5}
local memory, gate, accepted, calls, records, denied
local function init(count)
    memory = {t={}, spears={}}
    gate, accepted, denied = false, nil, false
    records = {[99]={x=60, y=8, type="b_gate_copper", id=99}}
    local centre = {active=true, u={}}
    R.state(memory).centres = {centre}
    for i=1,count do
        records[i] = {id=i, x=i*4, y=4, kind="iron"}
        centre.u[i] = i
    end
    view.era, view.town_x = ERA.copper, 5
end
ai = {
    unit = function(id) return records[id] end,
    units = function() return gate and {99} or {} end,
    class = function() return {range=600} end,
    find_site = function(_, x, y, opts)
        calls[#calls+1] = {x, opts.min}
        assert(#calls <= 16)
        if x == accepted then return x, y end
    end
}
T.b = function(_, key) assert(key=="tower_spacing_k") return 1000 end
B.centre_drop = function() return {x=6,y=6} end
B.tower_near = function() return false end
R.drops = function() return {} end
R.enemy_near = function() return denied end

local function next_turn(other)
    calls = {}
    view.time = view.time + 3200
    R.begin_step(view)
    for _=1,other or 0 do R.find_site("other", 0, 0, {min=1}) end
    return B.find_site(view, memory, T.guard(view))
end

-- Four rings per deposit. An unplaceable group used to hide its
-- fifth deposit forever, even across many retries of one order.
init(8)
accepted = 20
assert(not next_turn() and #calls==16)
assert(next_turn()==20 and #calls==1 and calls[1][2]==2)
assert(not memory.rm.tower_search)
accepted = 4
assert(next_turn()==4 and #calls==1)

-- The order ahead of the tower spent two calls. The unfinished
-- ring should be the first one tried on the next turn.
init(6)
assert(not next_turn(2))
assert(not next_turn(16))
accepted = 16
assert(next_turn()==16 and calls[1][2]==4)

init(10)
gate, accepted = true, 60
assert(not next_turn() and not next_turn())
assert(next_turn()==60 and #calls==9)
assert(not memory.rm.tower_search)

-- Keep checking safety after a retry. Complete a failed search,
-- then reconsider a resource near the beginning.
init(5)
assert(not next_turn())
accepted, denied = 20, true
assert(not next_turn() and #calls==4 and not memory.rm.tower_search)
accepted, denied = 4, false
assert(next_turn()==4)

-- A new age, a moved town and a shorter list must all recover.
init(6)
assert(not next_turn())
accepted, view.era = 4, ERA.bronze
assert(next_turn()==4)
accepted = nil
assert(not next_turn())
accepted, view.town_x = 4, 11
assert(next_turn()==4)
accepted = nil
assert(not next_turn())
memory.rm.centres = {}
assert(not next_turn() and not memory.rm.tower_search)

init(6)
memory.spears = nil
assert(not next_turn() and not memory.rm.tower_search)

-- The first four deposits use the turn. An exposed choke must
-- stay closed when its tile is free again on the next pass.
init(4)
R.drops = function() return {{x=48, y=25, built=true}} end
ai.choke_point = function(x, y) return x+3, y end
ai.memory = function(filter)
    assert(filter.enemy and filter.armed and filter.limit == 1)
    assert(filter.near[1]==51 and filter.near[2]==25 and filter.near[3]==10)
    return denied and {{x=53, y=25}} or {}
end
accepted = 51
assert(not next_turn() and #calls==16)
denied = true
assert(not next_turn() and #calls==1 and not memory.rm.tower_search)
assert(not next_turn() and #calls==16)
denied = false
assert(next_turn()==51 and #calls==1)

-- Search the other side of town when the first choke is unsafe.
init(0)
R.drops = function() return {{x=48, y=25, built=true}, {x=60, y=25, built=true}} end
ai.find_site = function(_, x, y) return x+1, y end
ai.memory = function(filter)
    assert(filter.near[1]==64)
    return {}
end
memory.rm.danger = {{x=42, y=25}}
assert(next_turn()==64)
memory.rm.danger = {}
ai.memory = function() return {} end
assert(next_turn()==52)
print("Classic multi-turn guard tower searches passed")
