-- A miner walking to a repair can look just like one walking to ore.
-- Attribute a tower hit only if the mining order is still current.
package.path = "data/ai/?.lua;" .. package.path
local R = require("classic_lua.resource")
local P = require("classic_lua.purchasing")
local D = require("classic_lua.dispatch")
local B = require("classic_lua.build")
local accepted, sent
local function command(ids)
    return accepted and "ok" or "refused", "none", sent or #ids, 99
end
ai = {
    gatherers=function() return {} end,
    gather=function() return "ok" end,
    build=function(ids) return command(ids) end,
    repair=function(ids) return command(ids) end,
    wall=function(ids) return command(ids) end,
    garrison=function(ids) return command(ids) end,
}

local function start()
    R.begin_step({time=1000})
    local m = {}
    accepted, sent = true, nil
    for _, id in ipairs({11,12,13}) do
        assert(R.send_to_gather(m, id, {kind="iron", id=316}))
    end
    return m, m.rm.mine_orders, {x=45,y=28,until_ms=0}
end

for _, name in ipairs({"repair", "build", "wall", "garrison"}) do
    local m, assigned, t = start()
    local status, _, count, new = P.send_crew(nil, m, {11,12}, ai[name], 80)
    assert(status == "ok" and count == 2 and new == 99)
    assert(not assigned[11] and not assigned[12] and assigned[13] == 316, name)
    R.note_mine(m, t, 1300, 11, {action="move"})
    assert(not t.mines, name)
    R.note_mine(m, t, 1300, 13, {action="move"})
    assert(t.mines[316] > 1300, name)
    assert(R.send_to_gather(m, 11, {kind="gold", id=314}))
    assert(assigned[11] == 314 and assigned[13] == 316)
end

-- On 2851 the builder died to the first shot. There was no live
-- action or target to consult when the tower was recorded.
do
    local m, assigned = start()
    P.send_crew(nil, m, {11}, ai.repair, 80)
    local tower = {id=71, player=2, x=72, y=63, range=500}
    R.note_tower(m, tower, 1300, 11)
    local seen = m.worker_towers[1]
    assert(seen.id == 71 and seen.radius == 6 and seen.until_ms == 121300)
    assert(not assigned[11] and not seen.mines and not seen.mine_until)
    R.note_tower(m, tower, 1400, 12)
    assert(seen.mines[316] == 601400 and seen.until_ms == 601400)
end

-- A partial receipt gives only a count and cannot identify the worker.
for _, case in ipairs({"partial", "refused", "zero"}) do
    local m, assigned = start()
    accepted, sent = case ~= "refused", case == "partial" and 1 or 0
    P.send_crew(nil, m, {11,12}, ai.repair, 80)
    assert(assigned[11] == 316 and assigned[12] == 316 and assigned[13] == 316, case)
    for _, id in ipairs({11,12}) do
        assert(D.can_join(id, "garrison", 30) == (case ~= "partial"))
    end
    assert(D.can_join(13, "garrison", 30))
end

-- On the same observation the nearest candidate still looks idle.
-- Leave that citizen on the paid foundation and send the next one.
do
    local m = start()
    local view = {receipts = {}}
    ai.reach = function() return true end
    local status, _, _, foundation = P.send_crew(view, m, {11}, ai.build, "depot", 12, 15)
    assert(status == "ok" and foundation == 99 and view.receipts.build == 1)
    local workers = {{id=11, x=12, y=15}, {id=12, x=15, y=15}}
    local w = B.find_builder(m, 12, 15, "depot", nil, workers)
    assert(w.id == 12)
    assert(B.find_builder(m, 12, 15, "depot", {id=99}, workers).id == 11)
    assert(P.send_crew(view, m, {11}, ai.repair, 99) == "ok")
    local code, why, count = P.send_crew(view, m, {11,12}, ai.garrison, 80)
    assert(code == "failed" and why == "crew_assigned" and count == 0)
    assert(not view.receipts.garrison and not view.receipts.refused)
    assert(P.send_crew(view, m, {12}, ai.garrison, 80) == "ok")
    assert(P.send_crew(view, m, {13}, ai.wall, "wall", 20, 21, 20, 28) == "ok")
    assert(not D.can_join(13, "repair", 99) and not D.can_join(13, "wall"))
    assert(not D.can_join(12, "repair", 80) and not D.can_join(11, "repair", 98))
    R.begin_step({time=2000})
    assert(P.send_crew(view, m, {11,12,13}, ai.repair, 98) == "ok")
end

-- Tracking field work explicitly keeps the two actual builders in the
-- tower recall on 2851. Another citizen walking past is left alone.
do
    local militia = require("classic_lua.militia")
    local m, assigned = start()
    P.send_crew(nil, m, {11}, ai.repair, 80)
    P.send_crew(nil, m, {12}, ai.repair, 81)
    P.send_crew(nil, m, {13}, ai.repair, 82)
    m.field_trips = {[11]={site=80}, [12]={site=81}, [14]={site=82}}
    local tower = {x=72, y=63, radius=6, until_ms=123000}
    m.worker_towers = {tower}
    ai.units = function(q)
        assert(q.category == "citizen" and q.near[3] == 9)
        return {11,12,13,14}
    end
    ai.unit = function(id)
        return {id=id, action="move", category="citizen", x=70, y=66, inside=id==14 and 99 or nil}
    end
    ai.reach = function() return true end
    local moved
    ai.move = function(ids, x, y, options)
        assert(x==39 and y==74 and options.forced)
        moved = table.concat(ids, ",")
        return "ok", "none", #ids
    end
    militia.flee({time=4000, town_x=39, town_y=74}, m)
    assert(moved=="11,12" and not tower.mines and not next(assigned))
    assert(not m.field_trips[11] and not m.field_trips[12] and m.field_trips[14])
    moved = nil
    militia.flee({time=5026, town_x=39, town_y=74}, m)
    assert(not moved)
end

-- Use the real resource caches. A stop can happen after the first
-- occupancy query and before another worker chooses a destination.
do
    local function helper(parent, name)
        for i=1,math.huge do
            local key, fn = debug.getupvalue(parent, i)
            assert(key, name)
            if key == name then return fn end
        end
    end
    local economy = require("classic_lua.econ")
    local rebalance = helper(helper(economy.update, "assign_gatherers"), "rebalance")
    local view = {time=9000}
    for _, result in ipairs({{"refused",0}, {"ok",0}, {"ok",1}}) do
        local ok = result[2] == 1
        R.begin_step(view)
        local m = {t={personality={moves_per_cycle=2}}, field_trips={[12]=316}}
        local rm = R.state(m)
        rm.lists.iron, rm.wanted.food = {11,12}, 1
        rm.mine_orders = {[11]=316,[12]=316}
        local stopped = 0
        ai.gatherers = function() return {[316]=2}, {[11]=316,[12]=316} end
        ai.stop = function(ids)
            assert(#ids==1 and ids[1]==12)
            stopped = stopped + 1
            return result[1], "none", result[2]
        end
        ai.unit = function(id)
            if id==316 then return {id=id, kind="iron"} end
            if stopped>0 and ok then return {id=id, action="idle"} end
            return {id=id, action="gather", target=316}
        end
        assert(R.gatherers(316)==2 and R.unit(12).action=="gather")
        local worker = ai.unit(12)
        rebalance(view, m, {[12]=worker})
        assert(stopped==1 and rm.mine_orders[11]==316)
        if ok then
            assert(worker.action=="idle" and R.unit(12).action=="idle")
            assert(worker.released.kind=="iron" and worker.released.crew==2)
            assert(not rm.mine_orders[12] and not m.field_trips[12])
            assert(rm.lists.idle[1]==12 and #rm.lists.iron==1 and R.gatherers(316)==1)
            assert(R.send_to_gather(m, 12, {kind="food", id=99}))
            assert(R.gatherers(316)==1 and R.gatherers(99)==1)
        else
            assert(worker.action=="gather" and not worker.released)
            assert(rm.mine_orders[12]==316 and m.field_trips[12])
            assert(#rm.lists.idle==0 and #rm.lists.iron==2 and R.gatherers(316)==2)
        end
    end
    -- Exercise the spending signal with the actual transfer pass.
    -- Never add miners or exceed the capacity to pay for a tower.
    local ERA = require("lib.era")
    local U = require("classic_lua.units")
    P.spend_income, P.adopt_requests = function() end, function() end
    U.class_tech = function() end
    U.cost = function(name) assert(name=="guard"); return {stone=148} end
    B.is_queued = function(m, name) assert(name=="guard"); return m.waiting end
    local function stone(era, n, stock, pending, sea)
        local v = {era=era, guard_class="guard", time=10000, stock={stone=stock}}
        R.begin_step(v)
        local m = {spears={}, waiting=pending, t={behavior={mining_limit=6}, island=sea,
            personality={demand_split=true,moves_per_cycle=3}}}
        local rm = R.state(m)
        rm.init, rm.wanted.food, rm.wanted.stone, rm.next_wanted = true, 1, 1, 20000
        local people = {}
        for i=1,n do
            rm.lists.stone[i] = i
            people[i] = {action="gather",target=317}
        end
        ai.stop = function() return "ok", "none", 1 end
        ai.gatherers = function() return {},{} end
        P.forecast(v, m)
        rebalance(v, m, people)
        assert(rm.wanted.stone==1 and #rm.lists.idle + #rm.lists.stone == n)
        return #rm.lists.stone
    end
    assert(stone(ERA.copper,4,147,true)==4)
    assert(stone(ERA.bronze,8,147,true)==6)
    assert(stone(ERA.bronze,5,148,true)==2)
    assert(stone(ERA.bronze,5,120,false)==2)
    assert(stone(ERA.stone,5,120,true)==2)
    assert(stone(ERA.dark,5,120,true)==2)
    assert(stone(ERA.copper,5,120,true,true)==2)
end

print("Classic crew and mine handoff checks passed")
