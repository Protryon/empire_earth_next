-- Run with the resource module for fishsea or its installed version.
package.path = "data/ai/?.lua;" .. package.path
local R = dofile(assert(arg[1]))
local T = require("classic_lua.tune")
local dock = {id=9, x=0, y=0, built=true}
local near, far = {id=21, x=4, y=0, amount=30}, {id=22, x=20, y=0, amount=20}
local boats = {{id=11, x=1, y=0}, {id=12, x=2, y=0}}
local fish = {[21]=near, [22]=far, [9]=dock}
local seas = {[0]=2, [1]=1, [2]=2, [4]=2, [20]=1}
local seen, ships = {}, {}
ai = {
    tile = function(x, y)
        assert(y == 0)
        seen[x] = (seen[x] or 0) + 1
        if seas[x] ~= nil then return {sea=seas[x]} end
    end,
    unit = function(id) return fish[id] end,
    units = function(q) assert(q.type == T.C.dock and q.built) return {dock.id} end,
    gatherers = function() return {} end,
    memory = function(q) assert(q.enemy and q.armed) return ships end,
    class = function(k) assert(k == "frigate") return {category="ship"} end,
}
local m = {spears={}, t={behavior={mining_limit=6}}}
R.state(m).fish = {near.id, far.id}
local time = 0
local function advance()
    time = time + 10000
    R.begin_step({time=time})
end
local function choose(n)
    local u = R.find_fish(m, dock, boats[n])
    return u and u.id
end
advance()
assert(choose(1) == far.id, "boat must stay on its own sea even when the closer fish is by the dock")
assert(choose(2) == near.id, "two boats on opposite coasts must not share the same choice")
assert(choose(1) == far.id and seen[1] == 1 and seen[20] == 1 and seen[4] == 1)
R.add_gatherers(far.id, 6)
assert(not choose(1), "a full patch must not send the boat across land")
m.spears = nil
advance()
assert(choose(2) == near.id, "the ordinary preference for a distant patch still requires connected water")
seas[4] = 1
advance()
assert(choose(1) == far.id, "ordinary fishing still prefers the farther patch on the same sea")
m.spears = {}
assert(choose(1) == near.id)
ships = {{x=5, y=0, type="frigate"}}
advance()
assert(choose(1) == far.id, "avoid known warships")
ships = {}
seas[4], seas[20] = 2, 2
advance()
assert(not choose(1))
seas[4] = 0
advance()
assert(choose(1) == near.id, "an unknown water region is inconclusive")
seas[4], seas[1] = 2, nil
advance()
assert(choose(1) == near.id)
seas[1], seas[4] = 1, 1
near.amount = 0
advance()
assert(not choose(1), "ignore depleted fish")
print("Checked fishing boat and fish water regions, visibility, step cache, threats and capacity")
