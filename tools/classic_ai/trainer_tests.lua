-- A unit request survives a raid. Exercise the real unit and building queues.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local C = require("classic_lua.tune").C
local R = require("classic_lua.resource")
local B = require("classic_lua.build")
local U = dofile(arg[1] or "data/ai/classic_lua/units.lua")
package.loaded["classic_lua.units"] = U
local barracks = C.barracks
local view = {era=ERA.copper, epoch=2, army_count=0, population=18, population_cap=100,
              army_strength=0, threat_strength=100, time=3000000, boats=0}
local site, alt, tech, memory, price, output
local say = print
function print(line) output[#output+1] = line end
ai = {get=dofile("tools/classic_ai/unit_columns.lua")}
function ai.units(q)
    if q.type == site then return {9} end
    if alt and q.type == "x_pagoda" then return {10} end
    return {}
end
function ai.unit(id) return {id=id, built=false, type=site} end
function ai.train() error("unfunded units must stay in the queue") end
function U.can_afford() return false end
function U.class_tech(_, name) return tech[name] end
function U.workers() return 12 end
function U.cost(name) return assert(price[name], name) end
U.ledger_cost = U.cost
function R.class_of(name) return {building=name==barracks} end

local function reset()
    memory = {t={epoch_count=15, personality={demand_split=true}}}
    tech = {
        spear={producers={barracks, "x_pagoda"}, epoch=1},
        sword={producers={barracks}, epoch=1},
        [barracks]={epoch=0, available=true},
        granary={epoch=0}, rider={producers={C.stable}, epoch=2},
        [C.stable]={epoch=2, available=true}
    }
    price = {spear={iron=30}, sword={gold=25}, [barracks]={wood=225}, granary={wood=90},
             rider={food=45}, [C.stable]={wood=225}}
    site, alt, output = barracks, false, {}
    view.era, view.epoch = ERA.copper, 2
    R.begin_step(view)
    U.request(view, memory, "spear", 4)
    site = false
end
local function tick()
    view.time = view.time+1026
    R.begin_step(view)
    U.update(view, memory)
    return B.is_queued(memory, barracks)
end

reset()
B.queue(view, memory, "granary", false, false)
assert(tick() and tick())
local queue = B.state(memory).q[1]
assert(#queue==2 and queue[1].class=="granary" and queue[2].class==barracks)
assert(R.state(memory).needs.wood==315 and R.state(memory).needs.iron==120)
assert(#output==2 and U.state(memory).waiting.spear==4)

reset()
site = barracks
assert(not tick(), "a foundation already counts")
site, alt = false, true
assert(not tick(), "the other existing producer can take the request")
alt = false
assert(tick(), "the remaining eligible producer was also lost")

reset()
U.cancel_request(memory, "spear", 4)
assert(not tick(), "a cancelled request must not trigger construction")
site = C.stable
U.request(view, memory, "rider", 2)
site = false
assert(not tick() and not B.is_queued(memory, C.stable), "a rider must not trigger a barracks or stable")
assert(U.state(memory).waiting.rider==2 and R.state(memory).needs.food==90)
reset()
tech.spear.obsolete = true
assert(not tick() and not U.is_requested(memory, "spear"))
reset()
tech[barracks].available = false
assert(not tick())
tech[barracks].available, tech[barracks].obsolete = true, true
assert(not tick())
tech[barracks].obsolete, tech[barracks].epoch = false, view.epoch + 1
assert(not tick())
reset()
view.era, view.epoch = ERA.stone, 1
assert(not tick())
for _, flag in ipairs({"deathmatch", "island", "planets"}) do
    reset()
    memory.t[flag] = true
    assert(not tick())
end
reset()
memory.t.personality.demand_split = false
assert(not tick())
reset()
site = barracks
U.request(view, memory, "sword", 3)
site = false
assert(tick() and #output==1 and R.state(memory).needs.wood==225)
say("Classic lost trainer checks passed")
