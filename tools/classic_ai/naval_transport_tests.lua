-- Docks provide sea transports. Mixed fleets can also have aircraft
-- and spacecraft, which cannot follow a voyage between two shores.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local N = require("lib.navy")
local Ferry = require("classic_lua.ferry")
local Sea = require("classic_lua.sea")
local Army = require("classic_lua.army")

local function get(f, name)
    for i=1,math.huge do
        local k, v = debug.getupvalue(f, i)
        assert(k, name)
        if k == name then return v end
    end
end

local list = {1,2,3,4,5,6,7,8}
local classes = {
    helicopter = {domain="land", transport_domain="air", transport=10},
    passenger = {domain="land", transport_size=1,can_board_sea=true},
    tank = {domain="land", transport_size=2,can_board_sea=true},
    space = {domain="space", transport=30},
    ship = {domain="sea", transport=14},
    empty = {domain="sea", transport=0},
}
local units = {
    {type="helicopter"}, {type="space"}, {type="ship", inside=77},
    {type="ship", cargo=1}, {type="ship"}, {type="empty"}, {type="ship"},
    {type="unknown"},
}
units[100],units[101]={type="passenger"},{type="passenger"}
ai = {
    class=function(k) return classes[k] end,
    unit=function(id) return units[id] end,
    units=function(q)
        if q.type=="b_dock" then return {90} end
        assert(q.category=="transport")
        return list
    end,
    keys=function(t)
        local keys={}
        for k in pairs(t) do keys[#keys+1]=k end
        return keys
    end,
}
local ship
N.plan = function(target, ids, ships)
    assert(#ships == 1)
    if target.player == 0 then
        assert(#ids==2 and table.concat(ships[1].seats,",")=="100,101")
    end
    ship = ships[1].id
    return {ships={ship}}
end
local function view()
    return {time=20000, era=ERA.atomic_modern, enemies={{player=2}}}
end
local function memory()
    return {ferry={next_island=0}, cross_ships={[5]=true},
        t={behavior={island_expansion_timer_medium=1},difficulty=1}}
end

-- A ferry must skip both busy ships as well as the non-naval units.
local citizens = {{id=100},{id=101}}
local patch = {id=10, kind="iron", x=38, y=25}
local m = memory()
assert(Ferry.request(view(), m, citizens, patch))
assert(ship==7, "non-naval ferry")
assert(Ferry.busy(m, 100))
assert(#N.transports()==5) -- shared API also supports callers without a domain
local boats = N.transports("sea")
assert(#boats==3 and boats[1].cargo==1 and boats[3].cap==14)
assert(#N.transports("air")==1 and N.transports("air")[1].id==1)
assert(#N.transports("space")==1 and N.transports("space")[1].id==2)

-- A raid cannot steal the ferry. A free ship can take the crossing.
local free = get(Sea.land, "free_ships")
assert(#free(m)==0)
local available = free(memory())
assert(#available==1 and available[1].id==7)
local cross = get(Army.update_groups, "cross_step")
local function group()
    return {id=25, units={100,101}, enemy=2, x=40, y=70}
end
local g = group()
ship = nil
cross(view(), {}, g)
assert(ship==5 and g.crossing.L.ships[1]==5)

-- A crossing cannot take the vessel already assigned to a sea raid.
local other = {sea={raid={phase="out",L={ships={5}}}}}
ship=nil
cross(view(),other,group())
assert(ship==7)

-- Eight tanks need two ships even though their head count fits in
-- one. Keep the group together until all sixteen places are ready.
local tanks=group()
tanks.units={}
for i=111,118 do
    units[i]={type="tank"}
    tanks.units[#tanks.units+1]=i
end
local waiting=view()
ship=nil
cross(waiting,other,tanks)
assert(not ship and not tanks.crossing.L and waiting.needs.crossing==2)
local planned=N.plan
N.plan=function(_,ids,ships)
    assert(#ids==8 and #ships==2)
    assert(#ships[1].seats==7 and #ships[2].seats==1)
    return {ships={ships[1].id,ships[2].id}}
end
other.sea.raid.phase="raid"
cross(view(),other,tanks)
assert(#tanks.crossing.L.ships==2)
N.plan=planned

-- No ship available. Both callers report the unmet lift to purchasing.
list = {1,2,3,4,6,8}
local v = view()
ship = nil
assert(not Ferry.request(v, memory(), citizens, patch))
assert(v.needs.stranded==2 and not ship)
assert(#free(memory())==0)
cross(v, {}, group())
assert(v.needs.crossing==2 and not ship)
print("naval transport tests passed")
