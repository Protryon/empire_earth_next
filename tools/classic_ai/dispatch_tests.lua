-- Integrated Classic dispatch checks. Run with Lua 5.5 from the repository root.
package.path = "data/ai/?.lua;" .. package.path
local D = require("classic_lua.dispatch")
local R = require("classic_lua.resource")
local A = require("classic_lua.army")
local G = require("lib.groups")
local P = require("classic_lua.purchasing")
local view = {time=0, town_x=50, town_y=50}
local m = {me=1, allies={[3]=true}, town_x=50, town_y=50,
    t={personality={}, behavior={mining_limit=6}}}
local records, seen, guards = {}, {}, {}
local orders, scans, fail, jobs = 0, 0, false, {}
local function unit(id, kind, player, x, y)
    local u = {id=id, category=kind, player=player, type=kind, x=x, y=y, hp=100, hp_max=100, attack=15}
    records[id] = u
    return u
end
local function order(ids)
    orders = orders + 1
    if fail then return "failed","rejected",0 end
    for _, id in ipairs(ids) do jobs[id] = nil end
    return "ok","",#ids
end
ai = {
    time=function() return view.time end,
    unit=function(id) return records[id] end,
    units=function(q) assert(q.category=="soldier") return guards end,
    seen=function(q) assert(q.armed and q.enemy) return seen end,
    memory=function() return {} end,
    get=function(ids, fields)
        local out={}
        for _, name in ipairs(fields) do
            out[name] = {}
            for i, id in ipairs(ids) do out[name][i] = records[id][name] end
        end
        return out
    end,
    keys=function(t)
        local keys={}
        for k in pairs(t) do keys[#keys+1]=k end
        table.sort(keys)
        return keys
    end,
    reach=function() return true end,
    gather=function(ids, target)
        local code = order(ids)
        if code=="ok" then jobs[ids[1]] = target end
        return code
    end,
    gatherers=function(with_workers)
        assert(with_workers)
        scans = scans + 1
        local n, by_id = {}, {}
        for id, site in pairs(jobs) do
            n[site] = (n[site] or 0) + 1
            by_id[id] = site
        end
        return n, by_id
    end,
    build=order,
    wall=function(ids) return order(ids) end,
    repair=function(ids) return order(ids) end,
    garrison=function(ids) return order(ids) end,
    move=function(ids) return order(ids) end,
    stop=function(ids) return order(ids) end,
}
local function tick(ms, events)
    view.time = ms
    R.begin_step(view)
    D.observe(view, m, events or {})
end
local w = unit(1,"citizen",1,50,50)
local far = unit(2,"citizen",1,78,50)
local house = unit(3,"building",1,82,50)
local rifle = unit(4,"soldier",2,67,51)
rifle.range = 600
local guard = unit(5,"soldier",1,80,50)
local buddy = unit(6,"soldier",1,76,50)
local other = unit(7,"soldier",2,50,55)
local gold = unit(8,"resource",0,84,50)
local safe = unit(9,"resource",0,47,57)
safe.kind, gold.kind, safe.amount, gold.amount = "gold", "gold", 500, 500
R.state(m).centres = {{active=true,u={8,9}}}

-- Two neighbors can be in the same resource center on opposite
-- sides of a claim, danger circle or a disconnected strip of land.
do
    local outer = unit(801,"resource",0,76,50)
    local inner = unit(802,"resource",0,74,50)
    outer.kind, inner.kind, outer.amount, inner.amount = "iron", "iron", 500, 500
    local state = {town_x=50, town_y=50, t={personality={},behavior={mining_limit=6}}}
    local rm = R.state(state)
    rm.centres = {{active=true,u={outer.id,inner.id}}}
    R.begin_step(view)
    local function pick()
        return R.find_resource_target(view,state,"iron",w,false)
    end
    assert(pick()==outer, "keep the original order when both sites qualify")
    local reach = ai.reach
    ai.reach = function(_,_,x) return x~=outer.x end
    assert(pick()==inner, "an unreachable mine hid its neighbor")
    ai.reach = reach
    rm.danger = {{x=86,y=50}}
    assert(pick()==inner, "a dangerous mine hid its neighbor")
    rm.danger = nil
    state.t.personality.claim_range = true
    assert(pick()==inner, "a mine outside the claim hid its neighbor")
    ai.reach = function(_,_,x) return x~=inner.x end
    assert(pick()==outer, "search outside the claim when its jobs are inaccessible")
    ai.reach = reach
    rm.danger = {{x=84,y=50}}
    assert(not pick(), "reject both dangerous sites")
    scans = 0
end

-- A dangerous approach to the first mine cannot hide a second job.
seen = {4}
tick(0)
assert(not D.home_under_attack(m) and D.offense_ready(m,"raid"))
assert(R.find_resource_target(view,m,"gold",w,false)==safe)
assert(not R.send_to_gather(m,1,gold))
local function refused(ids, command, ...)
    local code, reason, n = P.send_crew(nil, m,ids,command,...)
    assert(code=="failed" and reason=="unsafe_dispatch" and n==0)
end
refused({2,1},ai.garrison,house.id)
refused({1},ai.repair,house.id)
refused({1},ai.build,"granary",82,50)
refused({1},ai.wall,"wall",82,49,82,51)
assert(orders==0 and scans==1)
assert(P.send_crew(nil, m,{2},ai.garrison,house.id)=="ok")
assert(R.send_to_gather(m,1,safe))
assert(R.gatherers(safe.id)==1 and scans==1)
assert(R.send_to_gather(m,1,safe) and R.gatherers(safe.id)==1)
assert(scans==1)
-- Workers already exposed may move directly away from a shooter.
w.x = 63
assert(D.worker_ready(m,w,safe,"gather"))
w.x = 50
seen = {}
tick(1000)
assert(R.send_to_gather(m,1,gold))
assert(R.gatherers(gold.id)==1 and R.gatherers(safe.id)==0)
fail = true
assert(not R.send_to_gather(m,1,safe) and R.gatherers(gold.id)==1)
fail = false
assert(R.return_crew(m,{1})=="ok")
assert(R.gatherers(gold.id)==0 and scans==2)

-- Troops must be physically present. A wounded or embarked guard
-- cannot cover a forward wall. Interior work can continue.
guards = {5,6}
buddy.inside = 17
tick(2000)
assert(not D.wall_ready(m,81,50) and D.wall_ready(m,51,50))
buddy.inside, buddy.hp = nil, 25
tick(3000)
assert(not D.wall_ready(m,81,50))
buddy.hp = 100
tick(4000)
assert(D.wall_ready(m,81,50) and not D.wall_ready(m,91,50))

-- A remote battle, wild animals, friendly and zero damage do not
-- pin the main army. Damage at home overrides every launch path.
local function hit(victim, attacker, amount)
    return {kind="attacked", unit=victim, attacker=attacker, damage=amount}
end
unit(10,"soldier",3,49,49)
unit(11,"animal",0,49,49)
tick(5000,{hit(2,4,50),hit(1,10,3),hit(1,11,3),hit(1,4,0)})
assert(not D.home_under_attack(m))
tick(6000,{hit(1,4,20)})
assert(D.home_under_attack(m))
for _, task in ipairs({"attack","push","raid","landing","retaliate"}) do
    assert(not D.offense_ready(m,task))
end
assert(not D.wall_ready(m,81,50))
assert(R.send_to_gather(m,1,safe) and R.send_to_gather(m,2,gold))
assert(not R.send_to_gather(m,1,gold))
assert(P.send_crew(nil, m,{1},ai.repair,safe.id)=="ok")
local army = {}
local function group(role, task, x)
    local g = G.create(army,{role=role,task=task,x=x,y=50})
    g.cx,g.cy,g.units,g.phase,g.state,g.mission = 54,50,{5,6},"task","moving",2
    return g
end
local outgoing = group("army","attack",105)
local raid = group("raid","raid",95)
local fighting = group("push","push",96)
fighting.state = "fighting"
local aid = group("army","defend",87)
aid.mission = 3
A.review_dispatch(view,m,army)
assert(outgoing.task=="retreat" and outgoing.x==50 and outgoing.phase=="recover")
assert(raid.task=="retreat" and fighting.task=="push" and aid.task=="defend")
local waiting = group("army","attack",108)
assert(A.home_task(view,m,waiting) and waiting.task=="defend" and waiting.x==50)
assert(not A.home_task(view,m,aid))
waiting.state, waiting.way_t = "arrived", 5000
waiting.task_check = 6000
assert(A.home_task(view,m,waiting) and waiting.task_check == 21000)
assert(waiting.state == "arrived" and waiting.way_t == 5000, "a guard already on post should stay on post")
tick(29999)
assert(D.home_under_attack(m))
tick(30000)
assert(not D.home_under_attack(m) and D.offense_ready(m,"raid"))
rifle.x,seen = 55,{4,7}
tick(31000)
assert(D.home_under_attack(m))
seen = {7}
tick(55000)
assert(not D.home_under_attack(m))

-- Pacing is not progress. A stalled force comes back, the goal rests,
-- other targets stay eligible and a real fight can outlast the timer.
local stuck = group("army","attack",93)
local moving = group("army","attack",120)
fighting.cx,fighting.aims[5] = 80,4
A.review_dispatch(view,m,army)
stuck.cx, moving.cx = 53,60
tick(115000)
rifle.hp = 70
A.review_dispatch(view,m,army)
stuck.cx = 54
tick(175000)
A.review_dispatch(view,m,army)
assert(stuck.task=="retreat" and moving.task=="attack" and fighting.task=="push")
assert(not D.objective_ready(m,96,50) and D.objective_ready(m,120,50))
tick(355000)
assert(D.objective_ready(m,93,50))
-- A battery empties the normal aims while shelling a fortification.
-- At the first deadline only the current objective has taken damage.
local guns = group("raid", "raid", 130)
local orders_only = group("army", "attack", 145)
local previous = group("push", "push", 160)
local gap = group("raid", "raid", 175)
for _, g in ipairs({guns, orders_only, previous, gap}) do
    g.line = {id=800, hp=3000, gx=g.x, gy=g.y, task=g.task, firing=355000}
    assert(not D.review(m,g))
end
previous.line.gx = 130
tick(475000)
guns.line.hp, guns.line.firing = 2700, 475000
previous.line.hp = 2500
orders_only.line.firing = 475000
gap.line = nil
gap.opening = {task="raid", gx=175, gy=50, at=474000}
assert(not D.review(m,guns) and not D.review(m,gap))
assert(D.review(m,orders_only) == "stalled")
assert(D.review(m,previous) == "stalled")
tick(535000)
guns.line.hp = 3000
assert(not D.review(m,guns))
tick(595000)
guns.line.hp = 2700
gap.opening.confirmed = view.time
assert(D.review(m,guns) == "stalled" and D.review(m,gap) == "stalled")
-- A whole nearby party can guard the attack site for one raid
-- cooldown. A stale report, hostile fire or a long walk sends it home.
local ERA = require("lib.era")
local strategy = require("classic_lua.strategy")
army = {}
m.army, view.era = army, ERA.copper
local party = group("raid", "raid", 105)
party.cx, party.raid_sent, party.raid_n = 66, 550000, 10
party.units = {}
for id = 101, 110 do party.units[#party.units + 1] = id end
local function alarm(ms)
    tick(ms, {hit(1,4,20)})
    return D.response_post(view, m, party)
end
for id = 201, 203 do unit(id, "soldier", 2, 60, 50) end
seen = {201,202}
assert(not alarm(600000))
seen[3] = 203
records[203].inside = 99
assert(not alarm(601000))
records[203].inside = nil
local x, y = alarm(602000)
assert(x == 50 and y == 50)
party.cx = 67
assert(not alarm(603000))
party.cx = 66
unit(204, "building", 2, 58, 50).range = 600
seen[4] = 204
assert(not alarm(604000))
records[204].category = "ship"
assert(not alarm(605000))
seen[4] = nil
ai.reach = function() return false end
assert(not alarm(606000))
ai.reach = function() return true end
view.era = ERA.stone
assert(not alarm(607000))
view.era = ERA.copper
assert(alarm(608000))
A.review_dispatch(view, m, army)
assert(party.task == "defend" and party.radius == 8 and party.x == 50 and party.y == 50)
assert(party.respond_until == 608000 + A.RAID.gap_ms)
army.spots_t = view.time
assert(strategy.raid(view, m) == "active")
assert(army.next_raid == party.respond_until)
local released
ai.release = function(ids) released = ids end
seen = {}
tick(632000)
army.spots_t = view.time
local before = orders
assert(strategy.raid(view, m) == "released")
assert(orders == before and released == party.units and not G.role(army, "raid"))
assert(army.next_raid == party.respond_until, "releasing a guard must not restart the cooldown")
print("Classic global dispatch checks passed")

-- Idle workers keep their exploration order while the engine reports
-- a move. Two deaths within 90 seconds pause only new scouting trips.
do
    local MIL = require("classic_lua.militia")
    local state = {me=1, t={personality={demand_split=true}, behavior={mining_limit=6}},
                   town_x=50, town_y=50}
    local now = {time=1000, era=ERA.copper, town_x=50, town_y=50}
    local function step(ms)
        now.time = ms
        R.begin_step(now)
        D.observe(now, state, {})
    end
    seen, guards, fail = {}, {}, false
    ai.explore = order
    local first = unit(81,"citizen",1,50,50)
    local second = unit(82,"citizen",1,51,50)
    local spare = unit(83,"citizen",1,51,51)
    step(1000)
    local s = state.dispatch
    fail = true
    D.explore_idle(now, state, first)
    assert(not s.scouts)
    fail = false
    R.state(state).danger = {{x=50, y=50, t=500}}
    D.explore_idle(now, state, first)
    assert(not s.scouts, "already under attack when ordered to explore")
    state.rm.danger = {}
    for _, u in ipairs({first,second,spare}) do D.explore_idle(now, state, u) end
    first.action, second.action, spare.action = "move", "explore", "gather"
    D.review_scouts(state, records, 11000)
    assert(s.scouts[81] and s.scouts[82] and not s.scouts[83])
    local event = {kind="died", unit=81, type="citizen", killer=4}
    MIL.on_events(state, {event, event}, 12000)
    assert(s.scout_loss == 12000 and not s.scout_after, "count a death once")
    MIL.on_events(state, {{kind="died", unit=82, type="female_citizen", killer=4}}, 102000)
    assert(s.scout_after == 702000)
    step(701999)
    local previous = orders
    D.explore_idle(now, state, spare)
    assert(orders == previous)
    assert(R.send_to_gather(state, spare.id, safe), "real work must remain available")
    local damaged = unit(84, "building", 1, 49, 51)
    assert(P.send_crew(now, state, {spare.id}, ai.repair, damaged.id) == "ok")
    step(702000)
    D.explore_idle(now, state, spare)
    assert(s.scouts[83] == now.time)
    fail = true
    assert(not R.send_to_gather(state, spare.id, safe) and s.scouts[83])
    fail = false
    assert(R.send_to_gather(state, spare.id, safe) and not s.scouts[83])
    D.explore_idle(now, state, spare)
    R.crew_assigned(state, {83}, true)
    assert(not s.scouts[83])
    D.explore_idle(now, state, spare)
    MIL.on_events(state, {{kind="converted", unit=83}}, now.time)
    assert(not s.scouts[83] and s.scout_loss == 102000)
    D.explore_idle(now, state, spare)
    MIL.on_events(state, {{kind="died", unit=83, type="citizen"}}, now.time)
    assert(not s.scouts[83] and s.scout_loss == 102000)
    D.explore_idle(now, state, first)
    D.review_scouts(state, records, now.time + 300000)
    assert(not s.scouts)
    step(1100000)
    D.explore_idle(now, state, first)
    MIL.on_events(state, {event}, now.time)
    assert(s.scout_after == 702000, "a single later loss cannot restart the pause")
end
print("Classic idle scout checks passed")

-- The citizen has already left the unit table. The victim's last
-- tile is known even if the only visible raider is outside the town.
do
    local state = {me=1, town_x=50, town_y=50, allies={[3]=true}}
    local function lost(killer, x, y, kind)
        local frame = {time=1000}
        R.begin_step(frame)
        D.observe(frame, state, {{kind="died", type=kind or "citizen", unit=901, killer=killer, x=x, y=y}})
        return D.home_under_attack(state)
    end
    seen = {}
    unit(902, "soldier", 2, 79, 50)
    unit(903, "soldier", 3, 53, 50)
    assert(not lost(902), "old save without a tile")
    assert(not lost(nil, 53, 50), "no identified killer")
    assert(not lost(903, 53, 50), "friendly fire")
    assert(not lost(902, 76, 50), "remote worker")
    assert(not lost(902, 53, 50, "inf02_spearman"))
    assert(lost(902, 53, 50, "female_citizen"))
    assert(state.dispatch.x == 53 and state.dispatch.y == 50)
    assert(not D.offense_ready(state, "raid"))
end
print("Classic first-hit citizen alarm checks passed")

do
    -- A lone archer is outside the guard radius of the town centre.
    local patrol = group("army","defend",56)
    patrol.cx,patrol.mission,patrol.units = 57,1,{5,6,7,8,9,10}
    local crew = unit(920,"citizen",1,71,50)
    local shooter = unit(921,"soldier",2,78,50)
    local hostile = unit(922,"building",2,64,50)
    hostile.range = 500
    local original = ai.reach
    local function post(list)
        seen=list
        tick(810000,{hit(crew.id,shooter.id,20)})
        return D.relief_group(view,m,{patrol},12)
    end
    assert(not post({}),"unseen shooter")
    assert(not post({921,922}),"exposed approach")
    hostile.x = 84
    assert(not post({921,922}),"shooter next to a tower")
    unit(923,"soldier",2,49,50)
    assert(not post({921,923}),"closer threat at home")
    ai.reach = function() return false end
    assert(not post({921}),"unreachable")
    ai.reach=original
    patrol.mission=2
    assert(not post({921}),"outbound army")
    patrol.mission=1
    local second = group("army","defend",55)
    second.mission,second.cx,second.units=1,57,patrol.units
    second.cx = 56
    local troops = {groups={[second.id]=second, [patrol.id]=patrol}}
    second.radius, second.x = 12, 70
    assert(not D.relief_group(view,m,{patrol,second},12), "another patrol covers the shooter")
    second.x=50
    A.review_dispatch(view,m,troops)
    assert(m.dispatch.responder==patrol.id and patrol.x==71 and patrol.y==50 and second.x==50)
    assert(A.home_task(view,m,patrol) and patrol.x==71 and patrol.y==50)
    assert(A.home_task(view,m,second) and second.x==50,"one group per alarm")
    seen={}
    patrol.state="fighting"
    tick(816000)
    assert(A.home_task(view,m,patrol) and patrol.x==71,"hold the work site between shots")
    seen={923}
    tick(821000)
    assert(not D.covering(m,patrol,12),"yield to an attack in the core")
    seen={921}
    tick(823000)
    assert(D.covering(m,patrol,12))
    seen={921,922}
    hostile.x=70
    tick(824000)
    assert(not D.covering(m,patrol,12),"yield to a new tower")
    seen={}
    tick(835000)
    assert(not m.dispatch.responder and not m.dispatch.worker_attacker)
    assert(not D.relief_group(view,m,{patrol},12))
    local waiting = group("army","defend",50)
    waiting.cx, waiting.phase, waiting.radius = 50,"wait",12
    waiting.units, waiting.slots = {20,21,22,23,24,25},{{c="archer"}}
    local pending = {groups={[waiting.id]=waiting}}
    seen={921}
    tick(841000,{hit(crew.id,shooter.id,20)})
    for _, flag in ipairs({"wonder_defend", "wonder_id", "crossing", "air", "sea", "combat", "cover_landing"}) do
        waiting[flag]=true
        assert(not D.relief_group(view,m,{waiting},12),flag)
        waiting[flag]=nil
    end
    waiting.units[6]=nil
    assert(not D.relief_group(view,m,{waiting},12),"wait for at least six")
    waiting.units[6]=25
    A.review_dispatch(view,m,pending)
    assert(waiting.x==71 and waiting.relief_rally.x==50)
    seen={}
    tick(851000)
    A.review_dispatch(view,m,pending)
    assert(waiting.x==71 and waiting.phase=="wait")
    tick(867000)
    A.review_dispatch(view,m,pending)
    assert(waiting.x==50 and #waiting.slots==1 and not waiting.relief_rally)
end
-- A warning for a region can reach much further than a weapon.
-- Demand and hiring must agree with the actual order destination.
do
    local E = require("classic_lua.econ")
    local era = require("lib.era")
    local v = {time=0, town_x=50, town_y=50, era=era.bronze}
    local state = {town_x=50, town_y=50, cp={era=v.era, guard_class="tower"},
        dispatch={time=0, logs={}}, spears={}, t={personality={demand_split=true}, behavior={mining_limit=6}}}
    local mine = unit(81, "resource", 0, 68, 50)
    mine.amount, mine.kind = 500, "iron"
    local tower = unit(82, "building", 1, 63, 50)
    tower.built, tower.range = true, 500
    local foe = unit(83, "soldier", 2, 79, 50)
    foe.range = 300
    local miner = unit(84, "citizen", 1, 50, 50)
    R.state(state).centres = {{active=true, u={81}}}
    R.enemy_near = function() return true end
    ai.units = function(q)
        if q.category == "soldier" then return guards end
        return q.type == "tower" and {82} or {}
    end
    local gatherers = ai.gatherers
    ai.gatherers = function(with_workers)
        if with_workers then return gatherers(true) end
        return {}
    end
    R.find_forest_target = function() end
    seen = {83}
    local function check(cap)
        v.time = v.time + 1000
        R.begin_step(v)
        assert(E.gather_capacity(v, state, mine.kind) == cap)
        assert(R.land_jobs(v, state) == cap)
        assert(R.find_resource_target(v, state, mine.kind, miner) == (cap == 6 and mine or nil))
    end
    check(6)
    mine.kind = "stone"
    local class_info, stock = ai.class, ai.stock
    local price, bank = 148, 148
    ai.class = function(name)
        if name == "tower" then return {cost={stone=price}} end
        if class_info then return class_info(name) end
    end
    ai.stock = function() return {stone=bank} end
    check(0)
    -- Only the player's live tower price matters. A safe local
    -- assignment must still meet the same guard rules as metal.
    bank = 147
    check(6)
    price = 146
    check(0)
    price = nil
    check(0)
    price = 175
    tower.built = false
    check(0)
    tower.built, foe.x = true, 78
    check(0)
    foe.x, tower.range = 79, 499
    check(0)
    tower.range, state.cp.era = 500, era.stone
    check(0)
    state.cp.era = era.copper
    check(6)
    local write, events = print, {}
    print = function(line) events[#events+1] = line end
    fail = true
    assert(not R.send_to_gather(state, miner.id, mine))
    assert(R.gatherers(mine.id) == 0 and #events == 0)
    fail = false
    assert(R.send_to_gather(state, miner.id, mine))
    print = write
    assert(events[1] == "classic_lua quarry.resume worker=84 patch=81 kind=stone tower=82")
    jobs[miner.id] = nil
    R.remove_gatherer(state.rm, miner.id)
    state.cp.era = v.era
    ai.class, ai.stock = class_info, stock
    mine.kind = "gold"
    check(6)
    tower.range = 499
    check(0)
    tower.range, tower.built = 500, false
    check(0)
    tower.built, tower.attack = true, 0
    check(0)
    tower.attack, foe.x = 20, 78
    check(0)
    foe.x, foe.range = 79, 900
    check(0)
    foe.range, foe.x, mine.x, tower.x = 300, 80, 69, 64
    check(6)
    -- Let the tower protect a metal crew beyond the core. Quarries
    -- keep the shorter radius even if we could use more stone.
    mine.kind, ai.stock, ai.class = "stone", function() return {stone=0} end,
        function() return {cost={stone=175}} end
    check(0)
    mine.kind, ai.stock, ai.class = "iron", stock, class_info
    foe.x, mine.x, tower.x = 102, 90, 85
    check(6)
    mine.x, tower.x = 91, 86
    check(0)
    mine.x, tower.x, foe.x = 68, 63, 80
    state.cp.era = era.stone
    check(0)
    state.cp.era = v.era
    state.t.deathmatch = true
    check(0)
    state.t.deathmatch = nil
    state.t.island = true
    check(0)
    state.t.island = nil
    state.worker_towers = {{x=74, y=49, radius=9, until_ms=v.time+2000, mines={[mine.id]=v.time+2000}}}
    check(0)
    state.worker_towers = nil
    state.rm.danger = {{x=68, y=52}}
    check(0)
    state.rm.danger = {}
    -- An active alert and two advancing riders. An unarmed or
    -- severely hurt soldier cannot hold the mine for the next crew.
    local rider = unit(85, "soldier", 2, 84, 50)
    local first = unit(86, "soldier", 1, 68, 53)
    local second = unit(87, "soldier", 1, 68, 54)
    seen, guards = {83,85}, {86}
    check(6)
    -- The outpost needs matching troops even without a town alarm.
    mine.x, tower.x = 69, 64
    check(0)
    guards = {86,87}
    check(6)
    mine.x, tower.x, guards = 68, 63, {86}
    state.dispatch.alert = 1000
    check(0)
    guards = {86,87}
    second.hp = 49
    check(0)
    second.hp, second.attack = 50, 0
    check(0)
    second.attack = 15
    check(6)
    guards = {}
    rider.x = 85
    check(6)
    foe.x = 78
    check(0)
    seen, state.dispatch.alert = {83}, nil
    -- The mine is covered but this worker would walk through the enemy.
    foe.x = 55
    R.begin_step(v)
    assert(not D.mining_risk(state, mine))
    assert(not R.find_resource_target(v, state, mine.kind, miner))
    assert(not R.send_to_gather(state, miner.id, mine))
    foe.x = 79
    check(6)
    assert(R.send_to_gather(state, miner.id, mine))
    assert(R.gatherers(mine.id) == 1)
end

-- Off-island work can disappear while the ferry is crossing.
-- Do not turn a newly idle miner into an explorer of enemy territory.
do
    local old_reach, old_explore = ai.reach, ai.explore
    local now = {time=3000, era=ERA.copper, town_x=20, town_y=10}
    local state = {t={island=true, personality={}}}
    local worker = {id=43,x=50,y=17}
    local count = 0
    R.begin_step(now)
    ai.reach = function(x,y,tx,ty)
        assert(x==20 and y==10 and ty==17)
        return tx<30
    end
    ai.explore = function(ids)
        assert(#ids==1 and ids[1]==43)
        count = count+1
        return "ok"
    end
    D.explore_idle(now,state,worker)
    assert(count==0)
    worker.x=21
    D.explore_idle(now,state,worker)
    assert(count==1, "town scouts are still useful")
    worker.x=50
    state.t.deathmatch=true
    D.explore_idle(now,state,worker)
    state.t.deathmatch, state.t.island=false,false
    D.explore_idle(now,state,worker)
    assert(count==3)
    ai.reach, ai.explore = old_reach, old_explore
end

print("Classic guard response checks passed")
