-- Run from the repository root. The technology list can lag behind an
-- accepted command. Check it again when choosing and paying for mining.
package.path = "data/ai/?.lua;" .. package.path
local P = require("classic_lua.purchasing")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local RS = require("classic_lua.research")
local ERA = require("lib.era")

local memory = {t={epoch_count=15, cheats={}, personality={demand_split=true}, behavior={}}}
local view = {time=10000, era=ERA.bronze, epoch=3, boats=0, stock={food=300, wood=200, gold=0, iron=0, stone=0}}
local rm = R.state(memory)
local state = RS.state(memory)
state.started, state.next_time = true, 900000
local id = 4091
local t = {id=id, epoch=3, name="metal_working_tech", available=true, plain_producer=true,
    producers={"store"}, cost={food=150, wood=100}, producible=true}
local allowed, paid, live = true, 0, view.stock
rm.lists.gold = {1,2,3,4,5,6,7,8}
ai = {
    stock=function() return live end,
    techs=function() return {t} end,
    tech_allowed=function(k) assert(k == id) return allowed end,
    research=function(uid, k)
        assert(k == id and uid == 11 and allowed)
        paid, allowed = paid + 1, false
        return "ok", "none", 1
    end,
}
function U.tree() return {byId={[id]=t}} end
function U.workers() return 80 end
function U.count(p) assert(p == "store") return 1 end
function R.of_type(p) assert(p == "store") return {11} end
function R.unit(uid) assert(uid == 11) return {built=true, action="idle"} end
local function step(ms)
    view.time = view.time + ms
    R.begin_step(view)
    P.research(view, memory)
end

step(0)
assert(#state.ids[4] == 1 and state.mining_request[id] and paid == 0)
-- The original balance qualified but another order spent the surplus.
live = {food=300, wood=199}
step(1000)
assert(#state.ids[4] == 1 and paid == 0)
live, allowed = view.stock, false
step(1000)
assert(#state.ids[4] == 1 and paid == 0)

-- An age change repopulates the research list with the pending upgrade.
-- A purchase in this step must not create a second request or charge.
allowed = true
view.era, view.epoch = ERA.dark, 4
step(300000)
assert(paid == 1 and #state.ids[4] == 0 and not state.mining_request[id])
assert(rm.needs.food == 150 and rm.needs.wood == 100)
step(30000)
assert(paid == 1 and not state.mining_request[id])

-- The producer can be lost and replaced. Respect renewed permission.
allowed = true
step(300000)
assert(paid == 1 and #state.ids[4] == 1 and state.mining_request[id])
print("Classic live permission and payment checks passed")
