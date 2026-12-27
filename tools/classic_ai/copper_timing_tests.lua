-- A Stone army can meet the peacetime ratio before it can be replaced.
-- Exercise the real scheduling pass without a running simulator.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local B = require("classic_lua.build")
local P = require("classic_lua.purchasing")
local CIV = require("classic_lua.civ")

local SCHEDULE = 2500000
local home = true
local count, dropped
local workers, army = 64, 16

ai = {}
function ai.epoch(id) return {id=id, required_sol=4, current_sol=4} end
function T.epoch_timer_span() return 1000000 end
function R.of_type(name) return home and name == T.C.town_center and {12} or {} end
function B.has_later_requests() return true end
function U.military(_, _, requests)
    assert(not requests)
    return army
end
function U.workers() return workers end
function P.drop_units() dropped = dropped + 1 end
function P.drop_buildings() dropped = dropped + 1 end
function P.request_research(view, _, id)
    assert(id == view.epoch + 1)
    count = count + 1
end

local function check(due, opts)
    local era = opts.era or ERA.stone
    local view = {time=opts.now or 1894391, epoch=era, era=era, enemies={{epoch=opts.enemy or era}}}
    local memory = {t={personality={demand_split=true, standing_army_k=250, epoch_pressure_start_k=900},
                       epoch_end=12, behavior={}, cheats={}, deathmatch=opts.dm}}
    if not opts.direct then memory.spears = {} end
    local civ = CIV.state(memory)
    civ.next_advance = SCHEDULE
    civ.epoch_t = opts.stone or 1269903
    civ.next_garrison, civ.next_repair, civ.next_fortress = 5000000, 5000000, 5000000
    civ.counts_checked = true
    count, dropped = 0, 0
    P.upkeep(view, memory)
    assert(civ.advancing == due, "advance changed at " .. view.time)
    assert(count == (due and 1 or 0) and dropped == count * 2, "unpaid requests changed before the decision")
    if due then
        P.upkeep(view, memory)
        assert(count == 1 and dropped == 2, "repeated an outstanding request")
    end
end

-- Reproduce 2961 with a quarter as many soldiers as workers.
check(false, {})
check(false, {now=2399999})
check(true, {now=2400000})
check(true, {enemy=ERA.copper})
check(true, {direct=true})
check(true, {dm=true})
check(true, {era=ERA.copper})
check(false, {era=ERA.copper, stone=1700000})
army = 15
check(false, {direct=true})
check(true, {now=2400000})
home = false
check(false, {now=2400000})
print("Copper request timing, queues, catch-up, producer and other starts checked")
