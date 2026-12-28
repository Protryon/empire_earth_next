-- The engine exposes a conventional carrier both as an airbase and as a sea unit.
package.path = "data/ai/?.lua;" .. package.path
local A = require("classic_lua.army")
local P = require("classic_lua.purchasing")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local ERA = require("lib.era")
local avenger, f14, corsair = "a_carrierfighter13_avenger", "a_carrierfighter12_f_14", "a_carrierfighter11_corsair1"
local nexus, enterprise = "s13_nexus_carrier", "s11_enterprise_aircraft_carrier"
local decks, fighters, paid, order
ai = {keys=function() return {} end}
function ai.units(q)
    if q.category == "ship" then return {1} end
    if q.category == "building" then
        assert(q.built and q.type[1] == enterprise and q.type[2] == nexus)
        return decks
    end
    assert(q.type[1] == corsair and q.type[2] == f14 and q.type[3] == avenger)
    return fighters
end
function ai.get(ids)
    assert(ids[1] == 1 and #ids == #decks + 1)
    return {x={3,4,5}, y={7,8,9}, type={"frigate",nexus,enterprise}, held={}, inside={}}
end
function ai.class(k)
    if k == "frigate" then return {ai_kind=7, transport=40} end
    assert(k == nexus or k == enterprise)
    return {ai_kind=15, transport=15}
end
function U.production(_, name) return name == f14 and paid or 0 end
function P.request_unit(_, _, name, number)
    assert(not order)
    order = {name, number}
end
local function check(era, count, target, name, want)
    local memory = {t={epoch_count=15, difficulty=2, water_tiles=400, deathmatch=true,
        behavior={ship_maintenance_timer=4, ships_to_maintain_dm_hard=1, carrier_fighters_dm_hard=target}}}
    local view = {time=251000, era=era}
    order, decks = nil, {}
    for i=1,count do decks[i]=1+i end
    R.begin_step(view)
    A.naval_defense(view, memory)
    assert(view.needs.deck_capacity == 15*count)
    U.state(memory).waiting[corsair] = 2
    P.shipping(view, memory, view.needs)
    if want then
        assert(order and order[1]==name and order[2]==want)
    else
        assert(not order)
    end
end
fighters, paid = {6}, 1
check(ERA.digital, 0, 20)
check(ERA.digital, 1, 20, avenger, 11)
check(ERA.digital, 2, 20, avenger, 16)
check(ERA.atomic_modern, 1, 8, f14, 4)
check(ERA.atomic_ww2, 1, 8, corsair, 4)
check(ERA.atomic_ww1, 1, 8)
check(ERA.digital, 1, 4)
