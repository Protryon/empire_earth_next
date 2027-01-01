-- A long technology search may use up the turn before the fleet reports.
package.path = "data/ai/?.lua;" .. package.path
local P = require("classic_lua.purchasing")
local U = require("classic_lua.units")
local used, reads, upgrade, orders = 1800001, 0, 0, {}
local requested = {}
ai = {}
function ai.used() return used, 2000000 end
function ai.units(q)
    assert(q.category == "ship" and q.limit == 1)
    return {}
end
function ai.class(name)
    reads = reads + 1
    return {domain="sea", category="ship", speed=3, hp=100, cost={wood=150},
        attack=name == "cutter" and 7 + upgrade or 8}
end
function U.producers() return {100} end
function U.is_requested(_, name) return requested[name] end
function U.in_production() return false end
function P.request_unit(_, _, name, count)
    assert(count == 1 and not requested[name])
    orders[#orders+1], requested[name] = name, true
end
local view = {time=50000, costs={{type="cutter", military=true},{type="galley", military=true}}}
local memory = {ex={}}
local state = {req_t=10000}
local needs = {water_scout=true, fleet={have=0,size=1,state=state}}

P.shipping(view, memory, needs)
assert(reads == 0 and #orders == 0 and not memory.ex.patrol and state.req_t == 10000)
used = 1800000
P.shipping(view, memory, needs)
assert(reads == 4 and #orders == 1 and orders[1] == "galley" and memory.ex.patrol == "galley")
assert(state.req_t == 10000) -- the scout order also covers the fleet
requested = {}
needs.water_scout = false
used, upgrade = 1999081, 4
P.shipping(view, memory, needs)
assert(reads == 4 and #orders == 1 and state.req_t == 10000)
used, view.time = 800000, 51000
P.shipping(view, memory, needs)
assert(reads == 6 and #orders == 2 and orders[2] == "cutter" and state.req_t == view.time)
print("Classic warship purchase budget tests passed")
