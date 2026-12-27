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

print("Classic crew and mine handoff checks passed")
