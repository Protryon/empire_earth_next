-- Mine promotions must respect the workforce, safety checks and
-- the rules for starts without an established land economy.
package.path = "data/ai/?.lua;" .. package.path
local Civ = dofile(arg and arg[1] or "data/ai/classic_lua/civ.lua")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local C = require("classic_lua.tune").C
package.loaded["classic_lua.civ"] = Civ
local P = require("classic_lua.purchasing")
local ERA = require("lib.era")

local function helper(f, name)
    for i = 1, math.huge do
        local k, v = debug.getupvalue(f, i)
        assert(k, name)
        if k == name then return v end
    end
end
local town = helper(P.upkeep, "choose_garrison")
local capital = helper(P.upkeep, "choose_fortress")
local workers, random, drawn, scans, reached = {}, 0, 1, 0, true
local units = {
    [1]={type=C.settlement, x=0, y=0}, [2]={type=C.settlement, x=20, y=20},
    [3]={type=C.settlement, x=50, y=50}, [4]={type=C.town_center, x=0, y=0},
    [5]={type=C.town_center, x=20, y=20},
    [6]={amount=500, x=2, y=4}, [7]={amount=500, x=23, y=22},
    [8]={amount=500, x=18, y=22}, [9]={amount=0, x=50, y=50},
}
local settles, towns={1,2,3}, {4,5}
local enemies={}
ai = {
    memory=function(q)
        assert(q.armed and q.enemy)
        return enemies
    end,
    units=function(q)
        if q.type == C.settlement then return settles end
        if q.type == C.town_center then return towns end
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
    R.begin_step(view)
    if cap then capital(view,mem) else town(view,mem) end
    local target = cap and mem.civ.fortress or mem.civ.garrison
    assert(random == (target and target ~= saved and 1 or 0))
    return target
end
workers={[6]=6, [7]=4, [8]=3, [9]=30}
assert(pick(ERA.stone)==1 and scans==0)
assert(pick(ERA.stone,false,nil,2)==1 and scans==0, "an extra early epoch should not enable Copper behavior")
assert(pick(ERA.copper)==2 and scans==2)
assert(pick(ERA.bronze,true)==4 and scans==0)
assert(pick(ERA.dark,false,1)==1 and scans==0)
enemies={{player=3, x=20, y=20}}
assert(pick(ERA.bronze)==1, "skip the threatened mine even with more miners")
assert(pick(ERA.bronze,false,2)==1, "replace an exposed choice on the next promotion check")
enemies={}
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
enemies={{player=1, x=20, y=20}}
assert(not pick(ERA.bronze), "do not hold hiring for a settlement under fire")
-- At the early limit, require a full mining crew. Keep the
-- ordinary promotion cap outside the standard opening.
towns = {4,5}
settles, enemies = {1,2,3}, {}
units[6].px = nil
workers = {[6]=6, [7]=4, [8]=3, [9]=30}
local function extra(args)
    scans, random = 0, 0
    local v={era=args.era or ERA.copper, time=80000, boats=args.boats or 0}
    local m={t={personality={early_town_centers=2, demand_split=true}, behavior={mining_limit=args.limit or 6},
                deathmatch=args.dm, island=args.island, fills_garrison=not args.paid},
             dispatch={time=v.time, alert=args.alert}, civ={}}
    if args.opening then m.spears = {} end
    R.begin_step(v)
    town(v,m)
    assert(random==0, "no new random draw when asking for a busy mine")
    return m.civ.garrison
end
towns = {4}
assert(not extra{opening=true,island=true,era=ERA.prehistoric}, "keep the forage crew until Stone")
towns = {4,5}
assert(not extra{opening=true,island=true}, "the manifest alone cannot pay for an extra mine center")
assert(not extra{}, "the grant needs the engine hook")
ai.garrison_fill = function() error("no orders without a crew") end
assert(extra{}==2, "rank active gold and iron together")
assert(not extra{paid=true} and scans==0)
assert(not extra{dm=true} and scans==0)
assert(not extra{era=ERA.stone} and scans==0)
assert(extra{era=ERA.stone, opening=true}==2, "a full mine can earn its drop-off in Stone")
assert(not extra{era=ERA.stone, opening=true, alert=80001} and scans==0)
assert(not extra{era=ERA.stone, opening=true, dm=true} and scans==0)
assert(not extra{alert=80001} and scans==0)
assert(not extra{limit=0} and scans==0)
assert(not extra{limit=8}, "do not count exhausted mines")
towns = {4,5,10}
assert(not extra{} and scans==0, "other starts get at most one above the usual cap")
assert(extra{opening=true}==2, "another safe mine in Copper")
assert(extra{opening=true, era=ERA.stone}==2, "another safe mine in Stone")
assert(not extra{opening=true, paid=true} and scans==0)
assert(not extra{opening=true, alert=80001} and scans==0)
assert(not extra{opening=true, limit=8}, "every new center needs a full crew")
towns, settles = {4,5}, {1}
assert(extra{}==1, "a single candidate still has to earn the exception")
workers[6] = 5
assert(not extra{}, "no fallback to a lightly worked site")
workers[6], settles, enemies = 6, {1,2,3}, {{player=3, x=20, y=20}}
assert(extra{}==1, "reject a threatened site before ranking")
enemies = {}
reached = false
assert(extra{}==1)
reached = true
settles = {1}
local usual_request, usual_workers = U.is_requested, U.workers
U.is_requested = function() return true end
U.workers = function() return 49 end
assert(not extra{} and scans==0, "keep the ordinary hiring rule outside this opening")
assert(extra{opening=true, boats=5}==1, "a fully staffed mine can promote during hiring")
assert(not extra{opening=true, boats=6} and scans==0, "count workers on land")
assert(not extra{opening=true, paid=true}, "leave hiring open without a nearby spare crew")
do
    local previous, travel, seen = ai.units, R.travel_clear, ai.seen
    local pool, orders, blocked = {21,22,23,24}, {}, nil
    function ai.units(q)
        if q.category ~= "citizen" then return previous(q) end
        assert(q.near[1] == 0 and (q.near[3] == 16 or q.near[3] == 60))
        return pool
    end
    function ai.seen() return {} end
    function R.travel_clear(memory, c, ...)
        return c.id ~= blocked and travel(memory, c, ...)
    end
    function ai.garrison(ids, target)
        assert(target == 1)
        orders[#orders+1] = table.concat(ids, ",")
        return "ok", "none", #ids
    end
    for _, id in ipairs(pool) do
        units[id] = {id=id, type=C.citizen, category="citizen", x=3, y=2, action="idle"}
    end
    units[23].action, units[24].action = "gather", "gather"
    assert(not extra{opening=true, paid=true}, "two free workers are insufficient for five seats")
    units[23].waiting = true
    assert(not extra{opening=true, paid=true, boats=6}, "43 land workers")
    assert(not extra{opening=true, paid=true, alert=80001})
    assert(not extra{opening=true, paid=true, era=ERA.prehistoric})
    blocked = 23
    assert(not extra{opening=true, paid=true}, "the third worker needs a safe route")
    blocked = nil
    assert(extra{opening=true, paid=true, boats=5} == 1)
    assert(#orders == 1 and orders[1] == "21,22,23", "spare workers only, no free seats")
    units[1].garrisoned = 3
    units[23].waiting = nil
    assert(extra{opening=true, paid=true, era=ERA.stone} == 1)
    assert(#orders == 2 and orders[2] == "21,22", "only two seats left")
    units[1].garrisoned = nil
    local small = U.workers
    U.workers = function() return 90 end
    assert(not extra{opening=true, island=true, boats=6}, "84 land workers still need the crew")
    assert(not extra{opening=true, island=true, era=ERA.stone})
    assert(not extra{opening=true, island=true, alert=80001})
    assert(extra{opening=true, island=true, boats=5} == 1)
    assert(#orders == 3 and orders[3] == "21,22,23,24", "on an island active gatherers can join the crew")
    U.workers = small
    ai.units, R.travel_clear, ai.seen, ai.garrison = previous, travel, seen, nil
end
assert(not extra{opening=true, alert=80001} and scans==0, "do not compete with defense")
assert(not extra{opening=true, era=ERA.prehistoric} and scans==0)
assert(not extra{opening=true, era=ERA.dark} and scans==0)
assert(extra{opening=true, era=ERA.bronze}==1)
workers[6] = 5
assert(not extra{opening=true, era=ERA.bronze}, "still require a full crew in Bronze")
workers[6] = 6
U.is_requested, U.workers = usual_request, usual_workers
-- Check the scheduling decision itself before any crew is sent.
local function delay(era, paid, minutes)
    local civ = {advancing=true, counts_checked=true, next_garrison=0,
        next_repair=math.huge, next_fortress=math.huge}
    local m = {civ=civ, spears={}, t={personality={demand_split=true},
        behavior={town_center_upgrade_timer=minutes or 5}, fills_garrison=not paid}}
    P.upkeep({time=1000, era=era}, m)
    return civ.next_garrison - 1000
end
assert(delay(ERA.stone)==60000 and delay(ERA.copper)==60000)
assert(delay(ERA.stone, true)==60000 and delay(ERA.copper, true)==60000)
assert(delay(ERA.bronze, true)==300000 and delay(ERA.bronze)==300000)
assert(delay(ERA.prehistoric)==300000 and delay(ERA.copper, false, 0)==0)
ai.garrison_fill = nil

towns, enemies, settles = {}, {}, {2}
assert(delay(ERA.stone)==20000, "preserve the first town schedule")
U.is_requested = function() return true end
U.workers = function() return 1 end
assert(pick(ERA.prehistoric)==2, "a safe first town can still promote with citizens queued")
print("Settlement promotion checks passed")
