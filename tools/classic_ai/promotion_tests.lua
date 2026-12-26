-- A new town can boost metal deliveries without changing the number
-- of promotions, existing crew orders or random choices.
package.path = "data/ai/?.lua;" .. package.path
local Civ = dofile(arg and arg[1] or "data/ai/classic_lua/civ.lua")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local C = require("classic_lua.tune").C
local ERA = require("lib.era")

local function helper(f, name)
    for i = 1, math.huge do
        local k, v = debug.getupvalue(f, i)
        assert(k, name)
        if k == name then return v end
    end
end
local town = helper(Civ.update, "choose_garrison")
local capital = helper(Civ.update, "choose_fortress")
local workers, random, drawn, scans, reached = {}, 0, 1, 0, true
local units = {
    [1]={type=C.settlement, x=0, y=0}, [2]={type=C.settlement, x=20, y=20},
    [3]={type=C.settlement, x=50, y=50}, [4]={type=C.town_center, x=0, y=0},
    [5]={type=C.town_center, x=20, y=20},
    [6]={amount=500, x=2, y=4}, [7]={amount=500, x=23, y=22},
    [8]={amount=500, x=18, y=22}, [9]={amount=0, x=50, y=50},
}
local settles={1,2,3}
ai = {
    units=function(q)
        if q.type == C.settlement then return settles end
        if q.type == C.town_center then return {4,5} end
        return {}
    end,
    resources=function(q)
        scans = scans + 1
        if q.kind=="gold" then return {6,7,9} end
        assert(q.kind=="iron")
        return {8}
    end,
    reach=function(x) return reached or x ~= 20 end,
    random=function(lo,hi)
        random = random + 1
        assert(lo==1 and drawn<=hi)
        return drawn
    end,
}
R.unit = function(id) return units[id] end
R.gatherers = function(id) return workers[id] or 0 end
R.town = function() return 0, 0 end
R.class_of = function() return {garrison=5} end
U.workers = function() return 24 end
U.is_requested = function() return false end
local function pick(era, cap, saved, epoch)
    random, scans = 0, 0
    local view={era=era, epoch=epoch or era, time=80000}
    local mem={t={personality={}}, civ={garrison=saved}}
    if cap then capital(view,mem) else town(view,mem) end
    assert(random == (saved and 0 or 1))
    return cap and mem.civ.fortress or mem.civ.garrison
end
workers={[6]=6, [7]=4, [8]=3, [9]=30}
assert(pick(ERA.stone)==1 and scans==0)
assert(pick(ERA.stone,false,nil,2)==1 and scans==0, "an extra early epoch should not enable Copper behavior")
assert(pick(ERA.copper)==2 and scans==2)
assert(pick(ERA.bronze,true)==4 and scans==0)
assert(pick(ERA.dark,false,1)==1 and scans==0)
reached = false
assert(pick(ERA.bronze)==1, "a worked but inaccessible site is not a candidate")
reached = true
workers[8] = 2
assert(pick(ERA.bronze)==1, "keep the random winner on equal scores")
drawn = 2
assert(pick(ERA.bronze)==2)
-- Two by four tiles lies on the boundary. Use hundredths when present.
drawn = 1
units[6].px = 201
assert(pick(ERA.bronze)==2)
workers = {}
drawn = 3
assert(pick(ERA.middle)==3, "no miners means no change")
settles, drawn = {2}, 1
assert(pick(ERA.bronze)==2 and scans==0)
print("Settlement promotion checks passed")
