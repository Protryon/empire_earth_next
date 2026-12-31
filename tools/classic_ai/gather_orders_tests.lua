-- Use the real reassignment, gather receipts and damage callback.
-- The first optional argument selects a folder with the patched
-- mine routes. The second selects the gatherer release experiment.
package.path = "data/ai/?.lua;" .. package.path
if arg[1] then
    for _, name in ipairs({"resource", "militia"}) do
        package.preload["classic_lua." .. name] = assert(loadfile(arg[1] .. "/" .. name .. ".lua"))
    end
end
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local E = arg[2] and dofile(arg[2]) or require("classic_lua.econ")
local Militia = require("classic_lua.militia")

local function helper(fn, key)
    for i = 1, math.huge do
        local k, v = debug.getupvalue(fn, i)
        assert(k, key)
        if k == key then return v end
    end
end

local release = helper(helper(E.update, "assign_gatherers"), "rebalance")
local units, m, actions, accepted
local function begin(now)
    R.begin_step({time=now})
end
ai = {
    unit=function(id) return units[id] end,
    keys=function(t)
        local out = {}
        for k in pairs(t) do out[#out+1] = k end
        table.sort(out)
        return out
    end,
    stop=function(ids)
        actions[#actions+1] = "stop"
        return "ok", "none", #ids
    end,
    units=function() return {} end,
    memory=function() return {} end,
    resources=function() return {} end,
    reach=function() return true end,
    gatherers=function() return {[316]=2} end,
    gather=function(ids, target)
        actions[#actions+1] = "gather " .. target
        if not accepted then return "refused", "target", 0 end
        return "ok", "none", #ids
    end,
}
local function reset()
    units = {
        [316]={id=316, kind="iron", x=43, y=29, amount=2500},
        [317]={id=317, kind="gold", x=42, y=26, amount=2500},
        [90]={id=90, category="soldier", player=2, type="arch03_simple_bowman"}
    }
    m = {me=1, cp={era=ERA.bronze}, t={behavior={mining_limit=6}, personality={moves_per_cycle=1}}}
    R.state(m)
    actions, accepted = {}, true
    begin(0)
end

-- Assignment still frees the candidate and takes the next order.
-- Only an active job with a real target can run until its replacement.
for _, case in ipairs({"same","other","food","wood","stone","waiting","idle","empty","building","deathmatch"}) do
    reset()
    local rm = m.rm
    local key = (case=="food" or case=="wood") and case or "iron"
    units[316].kind = key
    rm.wanted.gold = 1
    rm.lists[key] = {1,2,3}
    local u = {id=3, action="gather", target=316, category="citizen"}
    if case == "stone" then m.cp.era = ERA.stone end
    if case == "waiting" then u.waiting = true end
    if case == "idle" then u.action = "idle" end
    if case == "empty" then u.target = nil end
    if case == "building" then u.action = "build" end
    if case == "deathmatch" then m.t.deathmatch = true end
    release({time=1000, era=m.cp.era}, m, {[3]=u})
    if case == "building" then
        assert(#actions==0 and #rm.lists.idle==0 and #rm.lists[key]==3)
    else
        assert(rm.lists.idle[1]==3 and #rm.lists[key]==2)
        local target = case=="other" and 317 or 316
        assert(R.send_to_gather(m, 3, units[target]))
        local live = arg[2] and (case=="same" or case=="other" or case=="food" or case=="wood")
        assert(table.concat(actions, ",")== (live and "" or "stop,") .. "gather " .. target, case)
        assert(#rm.lists.idle==0)
        if case=="other" then assert(rm.mine_orders[3]==317 and rm.lists.gold[1]==3) end
    end
end

local function hit(id, now, site, change)
    begin(now)
    local u = {id=id, action="move", player=1, category="citizen", x=63, y=55}
    units[id] = u
    R.send_to_gather(m, id, units[site])
    local e = {kind="attacked", unit=id, attacker=90, damage=12}
    if change then change(u,e) end
    Militia.on_events(m, {e}, now)
end
local function finish(id, now, kind, killer)
    begin(now)
    units[id] = nil
    Militia.on_events(m, {{kind=kind or "died", type="citizen", unit=id, killer=killer}}, now)
end
local function risk(site, y, inspect)
    return R.tower_risk(m, {id=7,x=43,y=y or 46}, units[site or 316], inspect)
end

reset()
hit(1, 1000, 316)
finish(1, 16000, "died", 90)
assert(not risk())
hit(2, 105000, 316, function(u) u.action, u.target = "gather", 316 end)
finish(2, 106000, "died", 90)
local blocked, reason = risk(316, 40, true)
if not arg[1] then
    -- The exact limits of 15 seconds from hit to death and
    -- 90 seconds between losses both count.
    assert(not blocked and m.road_until==166000)
    local function loss(id, t, x, y)
        hit(id, t, 316, function(u) u.x,u.y=x,y end)
        finish(id, t+1000, "died", 90)
    end
    local function blocked(ax,ay,x,y,inspect)
        return R.tower_risk(m,{id=1,category="citizen",x=ax,y=ay}, {id=316,x=x,y=y},inspect)
    end
    reset()
    loss(1,0,62,39)
    assert(not blocked(57,40,75,34))
    loss(2,90000,63,37)
    assert(blocked(57,40,75,34,true) and not m.road_report)
    assert(not R.tower_risk(m, {id=4, category="soldier", x=57,y=40}, {x=75,y=34}))
    assert(not R.tower_risk(m, {x=57,y=40}, {x=75,y=34}))
    assert(blocked(57,40,66,24))
    assert(blocked(60,38,76,39))
    assert(not blocked(65,25,66,24))
    assert(not blocked(62,39,55,45))
    assert(not blocked(62,39,65,39))
    assert(not blocked(63,37,75,34))
    assert(blocked(50,42,67,42))
    assert(not blocked(50,43,67,43))
    assert(not blocked(50,37,57,37))
    loss(3,92500,100,60)
    assert(blocked(57,40,66,24))
    assert(not blocked(99,58,103,65))
    begin(150999)
    assert(blocked(57,40,66,24))
    begin(151000)
    assert(not blocked(57,40,66,24))
    reset()
    loss(1,1000,44,60)
    loss(2,2000,44,63)
    assert(not blocked(44,45,43,29))
    assert(not blocked(44,45,41,55))
    assert(blocked(44,70,43,29))
    reset()
    loss(1,0,62,39)
    loss(2,90001,63,37)
    assert(not blocked(57,40,75,34))
    -- Close in time but more than six tiles apart.
    reset()
    loss(1,1000,60,37)
    loss(2,2000,67,37)
    assert(not m.road_until)
    -- The boundary counts. Avoiding a bad road must also work when
    -- a replacement job is a farm or a tree on that same route.
    loss(3,3000,73,37)
    local citizen = {id=8, category="citizen", x=66, y=37}
    assert(R.tower_risk(m,citizen,{id=91,kind="wood",x=78,y=37}))
    local report = m.road_report
    assert(report==4000)
    assert(R.tower_risk(m,citizen,{id=92,type="b_farm",x=78,y=37}))
    assert(report==m.road_report)
    -- An overlapping gold warning expires independently. Keep the
    -- first pair while the second pair is recorded.
    for id=4,5 do
        local now=id*2000
        hit(id,now,317,function(u) u.x,u.y=90,48 end)
        finish(id,now+1000,"died",90)
    end
    assert(blocked(66,37,78,37) and blocked(83,48,96,48))
    begin(64000)
    assert(not blocked(66,37,78,37) and blocked(83,48,96,48))
    begin(71000)
    assert(not blocked(83,48,96,48))
    -- A later order cannot erase the evidence of the original hit.
    reset()
    loss(1,1000,55,41)
    hit(2,3000,316,function(u) u.x,u.y=56,41 end)
    R.send_to_gather(m,2,units[317])
    finish(2,4000,"died",90)
    assert(blocked(50,41,62,41) and m.mine_losses[316].alert)
    assert(not m.mine_losses[317])
    -- Repeated deaths on the road south from town. The vacancy is
    -- real for workers arriving from another direction.
    reset()
    loss(1,1000,43,45)
    loss(2,2000,43,45)
    local town = {era=ERA.bronze, town_x=43, town_y=56, stock={wood=200}}
    m.t.personality.surplus, m.t.personality.wood_slots = 100, 4
    m.rm.centres = {{active=true, u={316}}}
    assert(R.land_jobs(town, m)==6)
    do
        local D=require("classic_lua.dispatch")
        local P=require("classic_lua.purchasing")
        local ready,assigned=D.mine_ready,ai.gatherers
        D.mine_ready=function() return false end
        town.stock.iron=1499
        local jobs,_,_,_,sites = R.land_jobs(town,m)
        assert(jobs==2 and not sites)
        ai.gatherers=function()return {} end
        jobs,_,_,_,sites=R.land_jobs(town,m)
        assert(jobs==0 and P.mine_to_claim(town,sites).id==316)
        local gold={kind="gold",x=43,y=58}
        town.stock.gold=1499
        assert(P.mine_to_claim(town,{sites[1],gold})==gold)
        town.stock.gold=1500
        assert(P.mine_to_claim(town,{gold,sites[1]}).id==316)
        town.stock.gold=nil
        town.stock.iron=1500
        assert(not P.mine_to_claim(town,sites))
        town.stock.iron,town.era=0,ERA.copper
        assert(P.mine_to_claim(town,sites).id==316)
        town.era=ERA.stone
        assert(not P.mine_to_claim(town,sites))
        town.stock.iron,town.era=nil,ERA.bronze
        D.mine_ready,ai.gatherers=ready,assigned
    end
    local far = {id=7, category="citizen", x=43, y=56}
    local local_job = {id=8, category="citizen", x=43, y=39}
    local blocked, why = R.tower_risk(m, far, units[316], true)
    assert(blocked and why=="route")
    local calls = #actions
    assert(not R.find_resource_target(town, m, "iron", far))
    assert(R.find_resource_target(town, m, "iron", local_job).id==316)
    assert(#actions==calls)
    -- The new check cannot grant an exception to tower fire.
    m.worker_towers = {{x=43,y=30,radius=5,until_ms=200000}}
    assert(R.tower_risk(m, local_job, units[316], true))
    m.worker_towers = nil
    begin(63000)
    assert(R.find_resource_target(town, m, "iron", far).id==316)
else
    assert(blocked and reason=="route" and not m.mine_losses[316].reported)
    assert(not risk(316,39) and not risk(317))
    -- Count the crew in place while the job search turns distant workers
    -- away. A worker on the spot can still fill one of the four vacancies.
    local town = {era=ERA.bronze, town_x=43, town_y=40, stock={wood=200}}
    m.t.personality.surplus, m.t.personality.wood_slots = 100, 4
    m.rm.centres = {{active=true, u={316}}}
    assert(R.land_jobs(town, m)==2 and not m.mine_losses[316].reported)
    local calls = #actions
    assert(not R.find_resource_target(town, m, "iron", {id=7, x=43, y=40}))
    assert(R.find_resource_target(town, m, "iron", {id=8, x=43, y=39}).id==316)
    assert(risk() and m.mine_losses[316].reported and #actions==calls)
    -- A local job is still subject to ordinary tower fire.
    m.worker_towers = {{x=43,y=30,radius=5,until_ms=200000}}
    assert(risk(316,39))
    begin(285999)
    assert(risk())
    begin(286000)
    assert(not risk() and R.land_jobs(town, m)==6)
    assert(R.find_resource_target(town, m, "iron", {id=7, x=43, y=40}).id==316)
end

for _, case in ipairs({"wrong","other","inside","late","no_killer","swapped","converted","ally",
                       "no_damage","stale","stone","deathmatch","refused","missing","wood","busy"}) do
    reset()
    hit(1,1000,316)
    finish(1,2000,"died",90)
    if case=="ally" then m.allies={[2]=true} end
    if case=="stone" then m.cp.era=ERA.stone end
    if case=="deathmatch" then m.t.deathmatch=true end
    if case=="refused" then accepted=false end
    local t=case=="late" and 92000 or 4000
    hit(2,t,case=="other" and 317 or 316,function(u,e)
        if case=="wrong" then u.action, u.target="gather",317 end
        if case=="inside" then u.x,u.y=43,41 end
        if case=="no_damage" then e.damage=0 end
        if case=="missing" then units[316]=nil end
        if case=="wood" then units[316].kind="wood" end
        if case=="busy" then u.action="build" end
    end)
    local kind=(case=="swapped" or case=="converted") and case or "died"
    finish(2,t+(case=="stale" and 15001 or 1),kind,case~="no_killer" and 90 or nil)
    assert(not risk() and not risk(317) and not m.road_until,case)
    assert(not m.mine_hits or not m.mine_hits[2],case)
end
-- On 49013 three idle citizens on the far side of a land boundary
-- kept the reachable workers behind them from taking any hunt.
do
    local hunt = helper(helper(E.update, "assign_gatherers"), "hunt")
    local herd, sent, checked, unsafe, refused
    local function reset_hunt(n)
        herd, sent, checked, unsafe, refused = {}, {}, 0, nil, nil
        for i = 1, n do herd[i] = {id=i, x=39+i, y=42} end
    end
    local function idle_workers(...)
        local list = {}
        for i, x in ipairs({...}) do list[i] = {id=i, x=x, y=44} end
        return list
    end
    function R.find_mines(_, _, count, near)
        assert(count == #herd)
        return herd
    end
    function ai.reach(x, y, tx, ty)
        checked = checked + 1
        return x ~= 34
    end
    function R.travel_clear(_, u, target, kind)
        assert(kind == "gather" and target.x and u.x ~= 34)
        return target.id ~= unsafe
    end
    function R.send_to_gather(_, id, target)
        sent[#sent+1] = {worker=id, animal=target.id}
        return id ~= refused
    end
    reset_hunt(2)
    local crew = idle_workers(34, 34, 34, 35, 36)
    assert(hunt({}, {}, crew, 2, true) == 0 and #sent == 2)
    assert(sent[1].worker == 4 and sent[1].animal == 1)
    assert(sent[2].worker == 5 and sent[2].animal == 2)
    assert(#crew == 3 and crew[1].id == 1 and crew[2].id == 2 and crew[3].id == 3)

    reset_hunt(3)
    unsafe, refused = 1, 1
    crew = idle_workers(35, 36, 37)
    assert(hunt({}, {}, crew, 3, false) == 2)
    assert(#sent == 2 and sent[1].animal == 2 and sent[2].animal == 3 and sent[2].worker == 2)

    reset_hunt(20)
    crew = {}
    for i = 1, 20 do crew[i] = {id=i, x=34, y=44} end
    assert(hunt({}, {}, crew, 20, false) == 20 and #sent == 0)
    assert(#crew == 20 and checked == 20 + 12, "only twelve additional route checks per pass")
end

print("Classic gathering and mine approach checks passed")
