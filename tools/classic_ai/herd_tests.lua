-- Run with Lua 5.5 from the repository root.
package.path = "data/ai/?.lua;" .. package.path
local M = require("classic_lua.militia")
local D = require("classic_lua.dispatch")
local R = require("classic_lua.resource")

local units, moves = {}, {}
ai = {
    unit=function(id) return units[id] end,
    class=function(kind) return {family=kind=="deer" and 0x11 or 0} end,
    move=function(ids, x, y, options)
        assert(x==30 and y==30 and options.forced)
        moves[#moves+1] = table.concat(ids, ",")
        return "ok", nil, #ids
    end,
}

local function start()
    units = {
        [1]={id=1, category="citizen", x=48, y=30, target=8},
        [2]={id=2, category="soldier", player=2},
        [3]={id=3, category="building", player=2},
        [4]={id=4, category="citizen", x=46, y=30, target=8},
        [5]={id=5, category="citizen", x=47, y=30, target=8},
        [6]={id=6, category="citizen", x=49, y=30, target=9},
        [7]={id=7, category="citizen", x=61, y=30, target=8},
        [8]={id=8, type="deer"},
        [9]={id=9, type="farm"},
        [10]={id=10, category="citizen", x=49, y=30, target=8, inside=22},
    }
    moves = {}
    local m = {me=1, town_x=30, town_y=30, t={personality={demand_split=true}}, allies={[3]=true}}
    R.bind_classes(m)
    R.begin_step({time=1000})
    R.state(m).lists.food = {4, 5, 6, 7, 10}
    return m
end

local function hit(m, enemy, damage)
    M.on_events(m, {{kind="attacked", unit=1, attacker=enemy, damage=damage}}, 1000)
end

local function loss(m, killer, time)
    units[1] = nil
    M.on_events(m, {{kind="died", unit=1, type="citizen", killer=killer}}, time)
end

local m = start()
assert(D.in_core(m, 46, 30) and not D.in_core(m, 46, 31))
hit(m, 2, 5)
assert(not R.herd_banned(m, 48, 30))
loss(m, 2, 6000)
assert(R.herd_banned(m, 48, 30) and R.herd_banned(m, 60, 30))
assert(not R.herd_banned(m, 61, 30) and not R.herd_banned(m, 46, 30))
local view = {town_x=30, town_y=30, time=6001}
M.flee(view, m)
assert(#moves==1 and moves[1]=="5" and m.rm.lists.idle[1]==5)
assert(table.concat(m.rm.lists.food, ",")=="4,6,7,10")
view.time = 6001 + R.HERD_BAN_MS
M.flee(view, m)
assert(#moves==1 and not R.herd_banned(m, 48, 30))

for _, reason in ipairs({"core", "allied", "own", "late", "miss", "no killer", "farm", "converted", "swapped",
                          "deathmatch", "island", "planets", "no town", "other personality"}) do
    m = start()
    if reason=="core" then units[1].x=46 end
    if reason=="allied" then units[2].player=3 end
    if reason=="own" then units[2].player=1 end
    if reason=="farm" then units[1].target=9 end
    if reason=="no town" then m.town_x=-1 end
    if reason=="other personality" then m.t.personality.demand_split=false end
    if reason=="deathmatch" or reason=="island" or reason=="planets" then m.t[reason]=true end
    hit(m, 2, reason=="miss" and 0 or 10)
    if reason=="converted" or reason=="swapped" then
        M.on_events(m, {{kind=reason, unit=1}}, 1500)
    end
    loss(m, reason~="no killer" and 2 or nil, reason=="late" and 6001 or 2000)
    assert(not m.rm.herd_bans, reason)
end

-- A nearby soldier never erases tower danger, including old saved records.
m = start()
hit(m, 3, 5)
hit(m, 2, 5)
loss(m, 2, 3000)
assert(R.herd_banned(m, 46, 30) and not m.rm.herd_bans[1].mobile)
m.rm.herd_bans = {{x=48, y=30, t=3000}}
M.flee({town_x=30, town_y=30, time=3001}, m)
assert(#moves==1 and moves[1]=="4,5")
do
    local era = require("lib.era")
    local v = {time=2500, era=era.copper, stock={food=750}}
    local town = {spears={}, rm={}, town_x=30, town_y=30, t={}}
    local ids, jobs = {}, {}
    ai.gatherers = function() return jobs end
    ai.units = function() return ids end
    for i=1,12 do
        local id = 100+i
        units[id] = {id=id, built=true}
        ids[i], jobs[id] = id, 1
    end
    R.begin_step(v)
    assert(not R.local_hunts(v,town,751))
    jobs[112] = 0
    assert(not R.local_hunts(v,town,750))
    jobs[112], units[112].built = 1, false
    assert(not R.local_hunts(v,town,750))
    units[112].built = true
    town.rm.local_hunts = R.local_hunts(v,town,750)
    assert(town.rm.local_hunts and R.hunt_allowed(town,{x=46,y=30}))
    assert(not R.hunt_allowed(town,{x=47,y=30}))
    v.era = era.stone
    town.rm.local_hunts = R.local_hunts(v,town,750)
    assert(not town.rm.local_hunts and R.hunt_allowed(town,{x=47,y=30}))
end
print("Classic outlying hunter checks passed")
