-- Run from the repository root with Lua 5.5.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local root = "data/ai/classic_lua"
package.loaded["classic_lua.tune"] = {C = {}}
local R = dofile(root .. "/resource.lua")
local function point(x, y) return {x=x, y=y} end
local memory = {}
local tower = {x=20, y=20, range=550}
local function risk(x, y, tx, ty)
    return R.tower_risk(memory, point(x, y), point(tx, ty))
end
R.begin_step{time=0}
assert(not risk(10,20,20,20))
R.note_tower(memory, tower, 0)
assert(risk(10,20,27,20)) -- round up to six tiles, plus one
assert(not risk(10,20,10,20))
assert(risk(20,20,20,20))
assert(not risk(15,20,10,20)) -- already under fire, heading out
assert(not risk(5,20,10,20)) -- beyond the end of the segment
assert(risk(5,20,35,20))
assert(risk(20,5,20,35))
assert(risk(5,27,35,27))
assert(not risk(5,28,35,28))
assert(risk(35,35,5,5))
R.note_tower(memory, tower, 5000)
assert(#memory.worker_towers == 1)
R.begin_step{time=120000}
assert(risk(5,20,20,20))
R.begin_step{time=125000}
assert(not risk(5,20,20,20))
R.note_tower(memory, {x=50, y=50, range=400}, 125001)
assert(#memory.worker_towers == 1)

-- The worker can already be absent. The killer must still be visible and hostile.
do
    package.loaded["classic_lua.resource"] = R
    local militia = dofile(root .. "/militia.lua")
    local visible = {
        [4] = {x=20, y=20, type="b_guard_tower_bronze", player=3, range=500},
        [5] = {x=20, y=20, type="b_guard_tower_bronze", player=4, range=500},
        [8] = {player=3},
        [6] = {x=20, y=20, type="inf04_short_sword", player=3, range=100},
    }
    ai = {unit=function(id) return visible[id] end}
    local function noted(kind, killer)
        local m = {me=2, allies={[4]=true}, t={personality={}}}
        militia.on_events(m, {{kind="died", type=kind, unit=99, killer=killer}}, 1000)
        return m.worker_towers ~= nil
    end
    assert(noted("citizen", 4) and noted("female_citizen", 4))
    assert(not noted("citizen", 5) and not noted("citizen", 6))
    assert(not noted("citizen", nil) and not noted("citizen", 7))
    assert(not noted("citizen", 8))
    assert(not noted("inf04_short_sword", 4))
end

do
    package.loaded["classic_lua.resource"] = R
    local militia = dofile(root .. "/militia.lua")
    local m, count = {}, 0
    local rm = R.state(m)
    rm.lists.stone = {1, 2, 3, 4}
    local units = {
        {action="gather", x=15, y=19},
        {action="move", x=16, y=20},
        {action="idle", x=17, y=20, inside=50},
        {action="build", x=19, y=20},
    }
    ai = {
        units = function(q)
            assert(q.category == "citizen")
            return {1, 2, 3, 4}
        end,
        unit = function(id) return units[id] end,
        reach = function(x) return x ~= 19 end,
        move = function(ids, x, y, options)
            assert(#ids == 1 and ids[1] == 1 and x == 1 and y == 2 and options.forced)
            count = count + 1
        end,
    }
    R.note_tower(m, tower, 0)
    R.note_tower(m, {x=21, y=20, range=550}, 0)
    militia.flee({time=100, town_x=20, town_y=20}, m)
    assert(count == 0)
    militia.flee({time=200, town_x=1, town_y=2}, m)
    assert(count == 1 and rm.lists.idle[1] == 1 and #rm.lists.stone == 3)
    militia.flee({time=120000, town_x=1, town_y=2}, m)
    assert(count == 1 and #m.worker_towers == 0)
end

-- After two minutes a new wave was sent to chop under the same
-- tower on 62304. The tile was fogged but the tower was on our map.
do
    local militia = dofile(root .. "/militia.lua")
    local m = {me=1}
    local live = {id=91, x=20, y=20, player=2, type="b_guard_tower_bronze", range=550}
    local visible, remembered, changed = false, {live}, {}
    ai = {
        tile=function(x,y) assert(x==20 and y==20); return {visible=visible} end,
        memory=function(q)
            assert(not visible and q.enemy and q.armed and q.buildings and q.near[1]==20 and q.near[2]==20)
            return remembered
        end,
        seen=function() assert(visible); return changed end,
        unit=function(id) assert(visible); if id==92 then return live end end,
    }
    local function check(ms)
        R.begin_step{time=ms}
        militia.flee({time=ms, town_x=26, town_y=20}, m)
        return R.tower_risk(m, point(12,20), point(20,20))
    end
    R.note_tower(m,live,0)
    assert(check(111000) and check(122000))
    assert(m.worker_towers[1].held)
    visible, changed = true, {92}
    live = {id=92, x=20, y=20, player=2, type="b_guard_tower_dark", range=800}
    assert(check(133000) and m.worker_towers[1].id==92 and m.worker_towers[1].radius==9)
    live, changed = nil, {}
    assert(not check(144000) and #m.worker_towers==0)

    visible = false
    R.note_tower(m,remembered[1],150000)
    remembered = {{player=2,x=20,y=20,type="b_fortress"}, {player=2,x=21,y=20,type="b_guard_tower_dark"}}
    assert(check(261000))
    assert(not check(270000) and #m.worker_towers==0)
    -- A sighting from before a change of allies can remain on the map.
    remembered = {{player=2,id=92,x=20,y=20,type="b_guard_tower_dark",range=800}}
    R.note_tower(m,remembered[1],300000)
    m.allies = {[2]=true}
    assert(check(411000))
    assert(not check(420000) and #m.worker_towers==0)
end

-- Game three. A distant worker was recalled on the way to iron 301.
-- Three later workers started from inside town. The warning must
-- survive a successful local assignment for future outpost workers.
do
    local m = {town_x=52, town_y=24, cp={epoch=3, era=ERA.bronze}, t={personality={}}}
    local rm = R.state(m)
    local site = {id=301, x=61, y=28, amount=500, kind="iron"}
    local from = point(52,27)
    local linked, enemies, assigned = true, {}, 0
    package.loaded["classic_lua.tune"].b = function(_, k) assert(k=="mining_limit"); return 6 end
    ai = {
        reach=function() return linked end,
        memory=function() return enemies end,
        unit=function(id) if id==301 then return site end end,
        gatherers=function() return {[301]=assigned} end,
        gather=function(ids, target) assert(ids[1]==2 and target==301); return "ok" end,
    }
    rm.centres = {{u={301}, active=true}}
    rm.mine_orders = {[1]=301}
    R.begin_step{time=4496180}
    R.note_tower(m, {x=58, y=53, range=500}, 4496180, 1, {action="move"})
    local function find(worker, t)
        R.begin_step{time=t or 4602329}
        return R.find_resource_target({epoch=m.cp.epoch, era=m.cp.era}, m, site.kind, worker, false)
    end
    assert(find(from) == site and find(point(53,24),4622329)==site and find(point(51,25),4632329)==site)
    assert(R.send_to_gather(m, 2, site) and rm.mine_orders[2]==301)
    assert(not find(nil) and not find(point(53,54)) and not find(point(64,28)))
    assert(not find(point(45,24)), "both inside, trip too long")
    assigned = 6
    assert(not find(from), "leave a full mine alone")
    assigned, enemies = 0, {{x=64,y=33}}
    assert(not find(from), "still avoid enemy influence")
    enemies, rm.danger = {}, {{x=61,y=29}}
    assert(not find(from), "still avoid a recent hit")
    rm.danger, linked = {}, false
    assert(not find(from), "town and worker must be connected")
    linked, site.kind = true, "stone"
    assert(not find(from))
    site.kind, m.cp.epoch, m.cp.era = "gold", 1, ERA.stone
    assert(not find(from))
    m.cp.epoch, m.cp.era, m.t.deathmatch = 2, ERA.copper, true
    assert(not find(from))
    m.t.deathmatch = false
    assert(find(from)==site)
    R.note_tower(m, {x=57, y=27, range=100}, 4602329)
    assert(not find(from), "second tower on the direct route")
    local blocked, reason = R.tower_risk(m, from, site, true)
    assert(blocked and reason=="crossing")
    assert(find(from, 5096180)==site and find(nil, 5096180)==site, "expiry")
end

-- A tower just outside the route still protects a difficult approach.
do
    local m = {town_x=79,town_y=69,cp={epoch=2, era=ERA.copper},t={}}
    local site = {id=222,kind="gold",x=76,y=64}
    local t = {x=45,y=50,range=500}
    R.state(m).mine_orders = {[3]=222}
    R.begin_step{time=3912299}
    R.note_tower(m, t, 3912299, 3)
    local at = point(79,69)
    assert(not R.tower_risk(m, at, site), "seed 353, short trip")
    R.note_tower(m, {x=55,y=69,range=500}, 3912299, 3)
    assert(R.tower_risk(m, at, site), "warning inside the buffer")
end
print("Classic tower route checks passed")
