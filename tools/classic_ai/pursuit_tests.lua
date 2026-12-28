-- Test the real assignment loop, with Classic's optional siege orders.
package.path = "data/ai/?.lua;" .. package.path
local G = dofile(arg and arg[1] or "data/ai/lib/groups.lua")
local function inner(fn, name)
    for i=1,math.huge do
        local key, value = debug.getupvalue(fn, i)
        assert(key, name)
        if key == name then return value end
    end
end
local fight = inner(inner(G.step, "group_step"), "fight")
local target, g, team, orders, notes, siege
local say = print
print = function(line) notes[#notes+1] = line end
ai = {
    keys=function(t)
        local keys={}
        for k in pairs(t) do keys[#keys+1]=k end
        table.sort(keys)
        return keys
    end,
    time=function() return 1 end, move=function() end,
    attack=function(ids, id)
        for _, u in ipairs(ids) do
            assert(not orders[u])
            orders[u]=id
        end
        return "ok"
    end,
}
local function unit(id, name, x, range)
    return {id=id, type=name, category="soldier", x=x, y=9, range=range or 0, attack=10}
end
local cat, spear = "gun_siege04_catapult", "inf04_phalanx"
local function start()
    g = {id=15, task="attack", mission=2, aims={}}
    target = {u=unit(100, spear, 17), p=0, kind="soldier"}
    team = {unit(1, cat, 10, 800),unit(2, spear, 10),unit(3, spear, 15)}
    orders, notes, siege, G.committed = {}, {}, {}, {}
end
local function assign()
    orders = {}
    return fight(g, team, {target}, siege)
end

-- Seven tiles from the gun. One soldier has already closed to two.
start()
assert(assign()==2)
assert(orders[1]==100 and not orders[2] and orders[3]==100)
assert(not g.tether and not g.tether_x and not g.tether_y)
assert(notes[1]=="classic_lua fort.cover id=15 gun_at=10,9 member=2 target=100 at=17,9")
assign()
assert(#notes==1)
target.u.x = 16
assert(assign()==3 and orders[2]==100)
-- Keep a live aim even if the target later leaves the six-tile radius.
target.u.x = 19
assert(assign()==3 and g.aims[2]==100)

-- Let the guns keep choosing freely, even after losing all escorts.
start()
target.u.x = 20
assert(assign()==1 and orders[1]==100)
start()
target.u.x = 21
assert(assign()==1 and orders[1]==100 and notes[1]:find("member=2"))
start()
target.u.x, team = 21, {team[1]}
assert(assign()==1 and orders[1]==100 and not next(notes))
start()
team[2].range = 500
assert(assign()==3 and orders[2]==100)
start()
target.u.x, target.u.y = 16, 10
assert(assign()==2 and not orders[2], "use squared distance")
start()
team[4] = unit(4, "gun_siege06_trebuchet", 13, 900)
assert(assign()==4 and orders[2]==100, "use the center of the current guns")
start()
G.committed[3] = true
assign()
assert(not orders[2] and not orders[3] and orders[1]==100)
start()
assign()
team = {team[2], team[3]}
assert(assign()==2 and orders[2]==100, "a lost battery must not hold the soldiers")

-- A separate formation rule has priority, including its buildings-only mode.
start()
g.tether, g.tether_x, g.tether_y = 12, 10, 9
assert(assign()==3 and not next(notes))
g.aims, g.tether, g.tether_buildings = {}, 2, true
assert(assign()==3)
g.aims, target.kind = {}, "tower"
assert(assign()==2 and not orders[2] and not next(notes))

for _, change in ipairs({
    function() siege=nil end, function() g.mission=1 end,
    function() g.sea=true end, function() g.air=true end,
    function() g.task="raid" end, function() g.task="push" end,
    function() g.task="defend" end, function() team[1].type="siege04_ram" end,
}) do
    start()
    change()
    assert(assign()==3 and orders[2]==100 and not next(notes))
end
-- Real group_step, with the gun center and distant wall from 2831.
-- Check the commands at the end of the step, not just the chosen targets.
local step = inner(G.step, "group_step")
local function replace(fn, name, replacement)
    for i=1,math.huge do
        local key = debug.getupvalue(fn, i)
        assert(key, name)
        if key==name then debug.setupvalue(fn, i, replacement); return end
    end
end
replace(step, "members", function()
    return team, 40, 77, 22, 120, 231
end)
replace(step, "candidates", function() return {target} end)
local moves, now = {}, 6391925
ai.time = function() return now end
ai.move = function(ids, x, y, flags)
    moves[#moves+1]={ids=table.concat(ids,","), x=x, y=y, forced=flags.forced}
    return "ok"
end
local function wall()
    start()
    g.units, g.home_x, g.way_t = {2,1,3}, -1, 0
    target.kind, target.u.category = "wall", "building"
    target.u.x, target.u.y = 38, 66
    team = {unit(2,spear,42),unit(1,cat,40,800),unit(3,spear,38)}
    for _,u in ipairs(team) do u.y=77 end
    moves = {}
    siege.battery, siege.escort = function() end, function() end
end
local function advance()
    step(g,{town_x=10,town_y=10,time=now},{},false,siege)
    assert(g.aims[1]==100 and orders[1]==100 and not orders[2] and not orders[3])
end
wall()
advance()
assert(#moves==0,"the group cannot march through its own fire order")
wall()
team[1].x, team[3].x = 44, 36
G.committed[3] = true
advance()
assert(#moves==1 and moves[1].ids=="2" and moves[1].forced)
assert(moves[1].x==40 and moves[1].y==77)
-- Don't issue a second forced walk until four seconds have passed.
now, orders, G.committed = now + 3999, {}, {}
advance()
assert(#moves==1)
now, orders = now+1, {}
advance()
assert(#moves==2 and moves[2].ids=="2,3")
-- A nearby target remains available. The gun is free to aim at the wall.
wall()
team[1].x = 45
local close = {u=unit(105,spear,46), p=1, kind="soldier"}
close.u.y = 77
replace(step,"candidates",function() return {target, close} end)
step(g,{town_x=10,town_y=10,time=now},{},false,siege)
assert(orders[2]==105 and orders[3]==105 and orders[1]==100 and #moves==0)

-- A first shot makes the same healthy target attractive to a second shooter.
local function target_pair(ranged, hp, change)
    start()
    team[2].range, team[3] = ranged and 500 or 0, nil
    target.u.x, target.u.hp, target.u.hp_max = 13, hp, 300
    local other = {u=unit(109,spear,13), p=0, kind="soldier"}
    other.u.hp, other.u.hp_max = hp, 300
    if change then change() end
    assert(fight(g, team, {target,other}, siege)==2)
    assert(orders[1]==100)
    return orders[2]
end
assert(target_pair(true,300)==100)
assert(target_pair(false,300)==109)
assert(target_pair(true,30)==109, "spread fire across equal targets once the threshold is reached")
assert(target_pair(true,300,function() siege=nil end)==109)
assert(target_pair(true,300,function() g.mission=1 end)==109)
assert(target_pair(true,300,function() g.task="raid" end)==109)
assert(target_pair(true,300,function() team[1].type=spear end)==109)
assert(target_pair(true,300,function() g.tether,g.tether_x,g.tether_y=6,10,9 end)==109)
assert(target_pair(true,300,function() g.focus=true; siege=nil end)==100)

-- A synthetic +60% modifier can break a close tie. Army orders
-- still decide which kinds of targets may compete for the shot.
local ERA = require("lib.era")
local musket, rider = "inf08_musketeer", "cav07_royal_cuirassier_sword"
local queries
local function aim(change)
    start()
    local home = {era=ERA.imperial}
    team = {unit(1, musket, 10, 500)}
    target.u.x = 13
    local other = {u=unit(103, rider, 14), p=0, kind="soldier"}
    queries = 0
    ai.damage = function(name, enemy)
        assert(name==musket and (enemy==spear or enemy==rider))
        queries = queries + 1
        return enemy == rider and 160 or 100
    end
    if change then change(home, other) end
    fight(g, team, {target,other}, siege, home)
    return orders[1]
end
assert(aim()==103 and queries==2)
assert(aim(function() team[2]=unit(2, musket, 10, 500) end)==103 and queries==2)
assert(aim(function(home) home.era=ERA.renaissance; g.task="raid" end)==103)
assert(aim(function(home) home.era=ERA.copper end)==103)
assert(aim(function(home) home.era=ERA.industrial end)==103)
assert(aim(function() g.aims[1]=100 end)==100 and queries==0)
assert(aim(function(_, b) b.p=1 end)==100)
assert(aim(function(_, b) b.u.x=16 end)==100)
assert(aim(function() G.committed[1]=true end)==nil and queries==0)
for _, change in ipairs({
    function(home) home.era=ERA.stone end, function(home) home.era=ERA.atomic_ww1 end,
    function() g.wait_gun=true end, function() g.sea=true end, function() g.air=true end,
    function() g.task="defend" end, function() g.crossing={} end, function() siege=nil end,
    function() g.tether,g.tether_x,g.tether_y=8,10,9 end,
    function() team[2]=unit(2,cat,10,800) end, function() ai.damage=nil end,
    function(_, b) b.u.type=spear end, function(_, b) b.kind="building" end,
}) do
    assert(aim(change)==100 and queries==0)
end

say("Classic siege pursuit and target selection checks passed")
