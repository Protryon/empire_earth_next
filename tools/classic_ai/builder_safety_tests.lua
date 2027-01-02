-- Exercise the real Classic repair, food, build and death passes. Keep
-- the military and wall policies fixed so the trip lifecycle is isolated.
package.path = "data/ai/?.lua;" .. package.path
local view, m, units, orders, wall_safe, route_safe, accepted, foe
local dispatch = require("classic_lua.dispatch")
function dispatch.worker_ready() return route_safe end
function dispatch.wall_ready() return wall_safe end
local ERA = require("lib.era")
local C = require("classic_lua.tune").C
local R = require("classic_lua.resource")
local B = require("classic_lua.build")
local CIV = require("classic_lua.civ")
local E = require("classic_lua.econ")
local MIL = require("classic_lua.militia")
local P = require("classic_lua.purchasing")

local function helper(fn, name)
    for k = 1, math.huge do
        local key, value = debug.getupvalue(fn, k)
        assert(key, name)
        if key == name then return value end
    end
end
local repair = helper(P.upkeep, "repair_buildings")
local assign = helper(P.construct, "assign_builders")
local start = helper(P.construct, "start_building")
local food = helper(E.update, "assign_gatherers")
package.loaded["classic_lua.walls"] = arg[1] and dofile(arg[1]) or {safe_site=function() return wall_safe end}

local function worker(id, x, y)
    units[id] = {id=id, player=3, category="citizen", type=C.citizen, action="idle", x=x or 47, y=y or 51}
    return units[id]
end
local function site(id, class, x, y, built)
    units[id] = {id=id, player=3, category="building", type=class, x=x, y=y, built=built or false,
                 hp=built and 50 or 1, hp_max=100}
    return units[id]
end
local function issue(action, ids, target)
    if not accepted then return "refused", "target", 0 end
    orders[#orders+1] = {action=action, id=ids[1], target=target}
    for _, id in ipairs(ids) do
        units[id].action, units[id].target = action, target
    end
    return "ok", "none", #ids, target
end
ai = {
    keys=function(t)
        local ids = {}
        for k in pairs(t) do ids[#ids+1] = k end
        table.sort(ids)
        return ids
    end,
    unit=function(id) return units[id] end,
    units=function(q)
        local ids = {}
        for _, id in ipairs(ai.keys(units)) do
            local u = units[id]
            if (not q.category or q.category == u.category) and (not q.type or q.type == u.type)
                    and (q.built == nil or q.built == u.built) and (not q.idle or u.action == "idle") then
                ids[#ids+1] = id
            end
        end
        return ids
    end,
    get=function(ids, fields)
        local cols = {}
        for _, f in ipairs(fields) do
            cols[f] = {}
            for i, id in ipairs(ids) do cols[f][i] = units[id][f] end
        end
        return cols
    end,
    memory=function() return {} end,
    reach=function() return true end,
    gatherers=function() return {} end,
    gather=function(ids, target) return issue("gather", ids, target) end,
    repair=function(ids, target) return issue("build", ids, target) end,
    build=function(ids, class, x, y)
        local b = site(200, class, x, y)
        return issue("build", ids, b.id)
    end,
    move=function(ids, x, y, opts)
        assert(x == m.town_x and y == m.town_y and opts.forced)
        return issue("move", ids)
    end,
    stop=function(ids) return issue("idle", ids) end,
    delete=function(ids)
        local code = issue("delete", ids)
        if code == "ok" then units[ids[1]] = nil end
        return code
    end,
}
function R.enemy_near(x, y) return foe and foe.x == x and foe.y == y or false end

local function step(ms)
    view.time = ms
    R.begin_step(view)
end
local function reset()
    view = {era=ERA.renaissance, epoch=6, town_x=47, town_y=51}
    m = {me=3, town_x=47, town_y=51, cp={era=view.era}, t={epoch_count=15, personality={}, behavior={}}}
    units, orders, wall_safe, route_safe, accepted, foe = {}, {}, true, true, true, nil
    R.state(m)
    step(1000)
end
local function sample(id, x, y, ms)
    units[id].x, units[id].y = x, y
    step(ms)
    R.check_field_trips(m, ms)
end
local function lost(id, ms)
    units[id] = nil
    step(ms)
    MIL.on_events(m, {{kind="died", unit=id, type=C.citizen, killer=999}}, ms)
end

-- A remote producer can be unsafe before a foundation ID exists. A
-- distant worker should never be sent only to be recalled on the
-- next review. Keep local workers eligible.
for _, class in ipairs({C.barracks, C.archery_range, C.siege_factory, C.stable}) do
    reset()
    local far = worker(1,58,61)
    foe = {x=67, y=61}
    assert(not B.find_builder(m,67,61,class,nil,{far}))
    assert(not B.builder_clear(m,far,site(300,class,67,61,false),true))
    local nearby = worker(2,59,61)
    assert(B.find_builder(m,67,61,class,nil,{far,nearby}) == nearby)
    assert(B.builder_clear(m,nearby,units[300],true))
    foe = nil
    assert(B.find_builder(m,67,61,class,nil,{far}) == far)
    foe = {x=63,y=51}  -- core boundary
    assert(B.find_builder(m,63,51,class,nil,{far}) == far)
    foe.x = 64
    assert(not B.find_builder(m,64,51,class,nil,{far}))
    m.t.deathmatch = true
    assert(B.find_builder(m,64,51,class,nil,{far}) == far)
    m.t.deathmatch, m.cp.era = false, ERA.stone
    assert(B.find_builder(m,64,51,class,nil,{far}) == far)
end
reset()
do
    local far = worker(1,47,51)
    foe = {x=67,y=61}
    assert(B.find_builder(m,67,61,C.house,nil,{far}) == far)
    assert(not start(view,m,{class=C.barracks,x=67,y=61},1))
    assert(#orders == 0 and not units[200])
    foe = nil
    assert(start(view,m,{class=C.barracks,x=67,y=61},1))
    assert(#orders == 1 and units[200].type == C.barracks)
end

-- A mobile order can use a free site in town if nobody can safely
-- open the first one. Check positions across more than one review.
do
    local old_find, old_cuts = B.find_site, B.blocks_cutters
    local old_place, old_danger, old_used = ai.can_place, ai.danger, ai.used
    local old_class = R.class_of
    local function prepare()
        reset()
        worker(1)
        foe = {x=67, y=61}
    end
    prepare()
    B.find_site = function() return foe.x, foe.y end
    B.blocks_cutters = function() return false end
    R.class_of = function() return {size=2} end
    ai.can_place = function() return true end
    ai.danger = function() return 0 end
    local req = {class=C.barracks, x=0, y=0}
    assert(start(view,m,req,1))
    local dx, dy = units[200].x - view.town_x, units[200].y - view.town_y
    assert(dx*dx+dy*dy >= 16 and dx*dx+dy*dy <= 144)
    assert(#orders == 1 and orders[1].id == 1)
    prepare()
    ai.used = function() return 790,1000 end
    assert(not B.trainer_fallback(view,m,C.stable,foe.x,foe.y))
    ai.used = old_used
    ai.danger = function() return 1 end
    assert(not B.trainer_fallback(view,m,C.archery_range,foe.x,foe.y))
    local first = m.bm.trainer_probe
    ai.danger = old_danger or function() return 0 end
    B.blocks_cutters = function() return true end
    assert(not B.trainer_fallback(view,m,C.siege_factory,foe.x,foe.y))
    assert(first ~= m.bm.trainer_probe and #orders == 0)
    assert(not B.trainer_fallback(view,m,C.house,foe.x,foe.y))
    assert(not B.trainer_fallback(view,m,C.stable,view.town_x,view.town_y))
    prepare()
    worker(2,60,61)
    assert(start(view,m,req,1))
    assert(units[200].x == foe.x and orders[1].id == 2)
    ai.can_place, ai.danger, R.class_of = old_place, old_danger, old_class
    B.find_site, B.blocks_cutters = old_find, old_cuts
end

-- A dangerous end of the active wall also bars the opposite end, the
-- completed gate and a second initial order. A quieter road stays open.
reset()
local wall = site(101, "b_wall_bronze", 97, 79)
local gate = site(102, "b_gate_bronze", 74, 51, true)
worker(1, 70, 60)
worker(2, 97, 30)
wall_safe = false
repair(view, m)
assign(view, m)
assert(not B.find_builder(m, 97, 79, wall.type) and #orders == 0)
wall_safe = true
step(2000)
m.worker_towers = {{x=84, y=69, radius=5, until_ms=80000}}
assert(B.find_builder(m, 97, 79, wall.type).id == 2, "choose a worker beyond the crossing")
units[wall.id] = nil
repair(view, m)
assert(#orders == 1 and orders[1].target == gate.id, "keep safe gate repairs open")

-- The 31-second repair pass would previously send a citizen per tile
-- to join a wall crew still on its way. Keep the long approach through
-- the 120-second builder check and across a wall upgrade.
reset()
for x = 97, 106 do site(x, "b_wall_bronze", x, 79) end
for id = 1, 12 do worker(id) end
units[1].action, units[2].action = "move", "move"
B.remember_wall(m, {1,2}, {ax=97, ay=79, bx=106, by=79})
step(32000)
repair(view, m)
sample(1, 80, 65, 119000)
assign(view, m)
assert(#orders == 0, "do not duplicate distant crews per tile")
units[1].action, units[1].target = "build", 100
sample(1, 81, 66, 154000)
lost(1, 155000)
assert(not m.builder_losses[1].hold)
sample(2, 83, 68, 158000)
lost(2, 159000)
for x = 97, 106 do units[x] = nil end
wall = site(180, "b_wall_middle", 102, 79)
step(250000)
assign(view, m)
repair(view, m)
assert(#orders == 0 and not B.find_builder(m, 97, 79, wall.type))
local outside = worker(20, 127, 79)
assert(not B.builder_clear(m, outside, wall), "a new route to the same failed site still waits")
local local_worker = worker(21, 102, 75)
assert(B.builder_clear(m, local_worker, wall))
assert(B.builder_clear(m, outside, {type=wall.type, x=130, y=60}))
local far = {x=110, y=80}
local danger, reason = R.tower_risk(m, units[3], far, true)
assert(danger and reason == "route")
assert(not R.tower_risk(m, nil, far, true))
assert(not R.tower_risk(m, {category="soldier", x=47, y=51}, far, true))
assert(not R.tower_risk(m, {category="citizen", x=80, y=66}, {x=48, y=50}, true))
assert(not R.tower_risk(m, local_worker, far, true))
foe = {x=83, y=68}
step(279000)
assert(R.tower_risk(m, units[3], far, true))
foe = nil
step(339000)
assert(not R.tower_risk(m, units[3], far, true) and not B.builder_clear(m, outside, wall))
foe = {x=83, y=68}
step(1059000)
assert(not B.builder_clear(m, outside, wall), "still occupied at the old timeout")
foe = nil
step(1119000)
R.check_field_trips(m, view.time)
assert(B.builder_clear(m, outside, wall) and not m.builder_losses)

-- A distant untouched Archery Range is not a local repair job.
-- Let a second worker join before a loss. Two failed trips through the
-- same crossing stop replacements, without stopping work on site.
reset()
local range = site(300, "b_archery_range", 68, 76)
worker(1)
repair(view, m)
assert(m.field_trips[1].site == 300 and m.field_trips[1].kind == "foundation")
local helper2 = worker(2)
step(15000)
assert(B.builder_clear(m, helper2, range))
sample(1, 49, 57, 40000)
lost(1, 41000)
repair(view, m)
assert(m.field_trips[2].site == 300)
assert(not B.builder_clear(m,worker(8),range), "only one distant replacement after a loss")
units[8] = nil
sample(2, 50, 58, 80000)
lost(2, 81000)
local fresh = worker(3)
assert(not B.builder_clear(m, fresh, range))
assert(B.builder_clear(m, worker(4,67,75), range))
assert(B.builder_clear(m, fresh, site(301,"b_archery_range",47,53)))
range.hp = 2
assert(not R.builder_kind(m,range.type,range), "normal crew once work starts")
range.hp = 1
range.built = true
assert(not R.builder_kind(m,range.type,range), "do not restrict repairs to a live building")
reset()
range = site(300, "b_archery_range", 68, 76)
worker(1)
repair(view,m)
range.hp = 4
lost(1,12000)
assert(not m.builder_losses, "the builder reached the job")

-- One retreat is a warning. Two interrupted trips to the exact same
-- unstarted site release it, unless work or a rescue is underway.
for _, reason in ipairs({"twice", "loss", "busy", "started", "refused", "new", "captured"}) do
    reset()
    range = site(300, "b_archery_range", 68, 76)
    worker(1)
    repair(view,m)
    route_safe = false
    step(31000)
    P.construct(view,m)
    assert(#orders == 2 and orders[2].action == "move" and not m.builder_losses[1].hold, reason)
    if reason == "new" then
        units[300] = nil
        range = site(301, "b_archery_range", 68, 76)
    end
    route_safe = true
    worker(2)
    step(41000)
    repair(view,m)
    assert(m.field_trips[2].site == range.id)
    if reason == "twice" then
        route_safe = false
    else
        lost(2,60000)
        if reason == "busy" then worker(3,68,75).target = range.id end
        if reason == "started" then range.hp = 2 end
        if reason == "refused" then accepted = false end
        if reason == "captured" then range.player = 4 end
    end
    step(71000)
    P.construct(view,m)
    local retired = reason == "twice" or reason == "loss"
    assert((units[range.id] == nil) == retired, reason)
    assert(B.stalled_site(view,m,range.type,68,76) == retired, reason)
    if reason == "refused" then
        accepted = true
        step(82000)
        P.construct(view,m)
        assert(not units[300] and B.stalled_site(view,m,range.type,68,76))
    end
end

-- A helper who finished the approach to a University can return to
-- the Town Center before the next construction survey. The assignment
-- stays exclusive for the step in which it was issued.
reset()
local helper_worker = worker(1)
local university = site(302,C.university,66,44)
local center = site(303,C.town_center,70,50,true)
assert(P.send_crew(view,m,{1},ai.repair,university.id)=="ok")
assert(not B.builder_clear(m,helper_worker,center))
step(2000)
assert(not B.builder_clear(m,helper_worker,center))
helper_worker.action, helper_worker.target = "idle", nil
step(3000)
assert(B.builder_clear(m,helper_worker,center))

-- A second failed journey to the same untouched Granary or mineral
-- drop releases that site. Its individual plots cannot be cancelled.
for _, class in ipairs({C.granary,C.settlement,C.town_center,C.farm,C.robotic_farm}) do
    reset()
    local b = site(311,class,66,71)
    local withdraw = class ~= C.farm and class ~= C.robotic_farm
    assert(R.withdrawable(m,b)==withdraw)
    worker(1)
    R.remember_builder(m,1,b)
    lost(1,41000)
    worker(2)
    R.remember_builder(m,2,b)
    lost(2,81000)
    worker(3)
    step(85000)
    P.construct(view,m)
    assert((units[311]==nil)==withdraw, class)
end
reset()
assert(not R.withdrawable(m,site(301,C.granary,47,51)))
assert(not R.withdrawable(m,site(302,"b_wall_bronze",68,76)))

-- Builders for two structures in the same street can be on the road
-- together. Interleaved deaths still count against the correct order.
reset()
local range_a, range_b = site(312,C.barracks,68,76), site(313,C.temple,72,76)
for i, b in ipairs({range_a, range_b, range_a}) do
    worker(i)
    assert(P.send_crew(view,m,{i},ai.repair,b.id)=="ok")
end
for i = 1,3 do
    sample(i,57,59,20000*i)
    lost(i,20000*i+500)
end
worker(4)
step(69000)
P.construct(view,m)
assert(not units[312] and units[313])

-- A University selected on top of a lost range would use the same
-- dangerous approach. Pick a home alternative, allow builders already
-- in the area and reopen long trips when the army holds the ground.
reset()
B.withdraw(m,site(302,"b_archery_range",68,76))
local planner = helper(B.find_site,"civic_site")
local function proposed() return 68,76 end
function ai.find_site(class,x,y,opts)
    assert(class==C.university and x==47 and y==51 and opts.max==11 and opts.safe)
    return 51,54
end
assert(planner(view,m,C.university,proposed)==51)
local approach = {type=C.university,x=67,y=77}
local home, local_builder = worker(1), worker(2,67,75)
assert(not B.builder_clear(m,home,approach) and B.builder_clear(m,local_builder,approach))
wall_safe = false
assert(not B.builder_clear(m,local_builder,{type="wall",x=67,y=77}))
wall_safe = true
assert(B.builder_clear(m,home,{type=C.university,x=60,y=74}))
for i=1,2 do
    units[i+3]={id=i+3,x=67,y=76,category="soldier",hp=80,hp_max=100,action="idle",attack=5}
    step(900000+i)
    assert(B.builder_clear(m,home,approach)==(i==2))
end
assert(planner(view,m,C.university,proposed)==68)
units[4],units[5]=nil,nil
local tower = site(101,require("classic_lua.tune").guard(m.cp),70,77,true)
tower.attack, tower.range = 10,600
step(910000)
assert(B.builder_clear(m,home,approach))

-- Game 7, Red. Use the reported order and loss times for the first
-- two builders killed at each site. Approximate the last live samples
-- with the death coordinates and assume the route looked safe on dispatch.
-- The next pass must release each one-hit-point site instead of sending
-- another distant worker. This isolates the policy from later combat.
for _, record in ipairs({
    {"b_guard_tower_bronze",63,68, {6191378,6213421,77,55}, {6360171,6428246,77,55}},
    {C.temple,61,75, {6725730,6766086,82,55}, {6901324,6976716,75,55}},
    {C.university,58,59, {6669765,6742488,77,55}, {6964575,7041625,76,55}},
    {C.barracks,55,55, {6922536,6986851,77,55}, {6964575,7050631,76,55}},
}) do
    reset()
    m.town_x, m.town_y, view.town_x, view.town_y = 100,50,100,50
    m.cp.era, view.era = ERA.bronze, ERA.bronze
    local class, x, y, a, b = table.unpack(record)
    worker(1,100,50)
    step(a[1])
    assert(P.send_crew(view,m,{1},ai.build,class,x,y)=="ok",class)
    local function first_loss()
        sample(1,a[3],a[4],a[2]-100)
        lost(1,a[2])
    end
    if b[1] >= a[2] then first_loss() end
    worker(2,100,50)
    step(b[1])
    assert(P.send_crew(view,m,{2},ai.repair,200)=="ok",class)
    if b[1] < a[2] then first_loss() end
    sample(2,b[3],b[4],b[2]-100)
    lost(2,b[2])
    worker(3,100,50)
    step(b[2]+3001)
    P.construct(view,m)
    assert(not units[200] and #orders==3 and orders[3].action=="delete",class)
end

-- A Granary and its farthest plots have different IDs. Two deaths on
-- a nearly straight approach suppress far builders even without the
-- old six-tile detour signal.
reset()
worker(1)
assert(start(view, m, {class=C.granary, x=64, y=75}, 1))
assert(m.field_trips[1].site == 200)
sample(1, 81, 66, 71000)
lost(1, 72000)
local field = site(201, C.farm, 62, 77)
worker(2)
step(125000)
assert(start(view, m, {class=C.farm, x=0, y=0}, 1))
sample(2, 83, 68, 204000)
lost(2, 205000)
assert(not m.field_delays and m.builder_losses[1].hold)
worker(3)
step(330000)
site(202, C.farm, 66, 73)
repair(view, m)
assign(view, m)
start(view, m, {class=C.farm, x=0, y=0}, 1)
assert(#orders == 2 and #B.available_citizens() == 1)
function R.find_farm() end
function R.find_mines() return {} end
function R.find_resource_target() end
function R.find_forest_target() return {id=700, kind="wood", x=48, y=52} end
m.rm.wanted.food = 1
food(view, m)
assert(#orders == 3 and orders[3].action == "gather", "idle worker takes a different safe job")
worker(4, 64, 77)
step(331000)
assign(view, m)
assert(#orders == 4 and orders[4].id == 4, "local field work remains possible")

-- A direct drop-site build, its replacement and later explicit orders
-- share the warning. A rejected repair or an unrelated job does not.
reset()
worker(1)
P.send_crew(nil, m, {1}, ai.build, C.settlement, 60, 69)
sample(1, 62, 53, 145000)
lost(1, 146000)
worker(2)
step(265000)
assign(view, m)
sample(2, 63, 52, 412000)
lost(2, 413000)
worker(3)
units[200] = nil
step(535000)
start(view, m, {class=C.settlement, x=60, y=69}, 1)
assert(#orders == 2)
site(220, C.settlement, 60, 69)
repair(view, m)
assign(view, m)
assert(#orders == 2)
assert(B.builder_clear(m, units[3], {x=60, y=69, type=C.barracks}))

-- A crew already walking away from town gets another safety check.
-- If the retreat would cross a hostile tower, stop instead of forcing
-- the citizen through the tower. Retasked citizens remain untouched.
for _, reason in ipairs({"wall", "road", "stop", "handoff", "refused"}) do
    reset()
    local w = worker(1)
    wall = site(100, "b_wall_bronze", 100, 79)
    accepted = reason ~= "refused"
    repair(view, m)
    w.x, w.y = 74, 62
    if reason == "handoff" then R.send_to_gather(m, w.id, {id=700, kind="wood"}) end
    wall_safe, route_safe = reason ~= "wall", false
    if reason == "stop" then m.worker_towers = {{x=62, y=57, radius=4, until_ms=200000}} end
    step(75000)
    P.construct(view, m)
    assert(not m.field_trips)
    if reason == "handoff" then assert(#orders == 2 and w.action == "gather")
    elseif reason == "refused" then assert(#orders == 0)
    else
        assert(#orders == 2 and w.action == (reason == "stop" and "idle" or "move"), reason)
        assert(m.rm.lists.idle[1] == 1)
    end
end

-- A worker reached the shore at (84,62) and kept returning to idle
-- beside an untouched Dock at (86,61). Only repeated accepted attempts
-- from the same tile that actually end idle should release this site.
function ai.class() return {size=3} end
for _, reason in ipairs({"idle","other","busy","reserved","moving","distant","started","refused","active","lost",
        "pending","built","captured","inside"}) do
    reset()
    local d = site(403, C.dock, 86, 61)
    local w = worker(1,reason == "distant" and 70 or 84,62)
    for i=1,3 do
        step(30000*i)
        if reason == "other" then w = worker(i,84,62) end
        if i == 2 and reason == "refused" then accepted = false end
        local ok = P.send_crew(view,m,{w.id},ai.repair,d.id) == "ok"
        assert(ok == accepted)
        accepted = true
        if i < 3 or reason ~= "active" then w.action, w.target = "idle",nil end
        if reason == "moving" then w.y = w.y+1 end
        if i == 3 then
            if reason == "busy" then worker(4,88,62).target = d.id end
            if reason == "reserved" then
                local helper = worker(4,70,60)
                helper.action = "move"
                R.remember_builder(m, helper.id, d)
                assert(m.field_trips[helper.id].site == d.id)
            end
            if reason == "started" then d.hp = 2 end
            if reason == "lost" then d.player = 4 end
            if reason == "captured" then w.player = 4 end
            if reason == "inside" then w.inside = 901 end
            if reason == "pending" then d.pending = true end
            if reason == "built" then d.built = true end
        end
        step(view.time+4000)
        P.construct(view,m)
        step(view.time+4000)
        P.construct(view,m)
        local retired = (i == 3 and reason == "idle")
        assert((units[d.id] == nil) == retired,reason)
        assert(B.stalled_site(view,m,C.dock,86,61) == retired,reason)
    end
end

-- 56718 P1 alternates between the same two shore positions.
-- Let the builder approach and wait for three failed returns.
for _, class in ipairs({C.dock,C.navy_yard}) do
    reset()
    local b = site(403,class,92,72)
    local u = worker(1,92,68)
    for i=1,4 do
        step(i*30000)
        assert(P.send_crew(view,m,{u.id},ai.repair,b.id) == "ok")
        if i % 2 == 1 then u.x,u.y = 91,69 else u.x,u.y = 92,68 end
        u.action,u.target = "move",b.id
        step(view.time + 4000)
        P.construct(view,m)
        assert(units[b.id], "leave the worker moving")
        u.action,u.target = "idle",nil
        step(view.time + 4000)
        P.construct(view,m)
        assert((not units[b.id]) == (i == 4))
    end
end

-- 56711 P1 sent the same worker repeatedly from (61,15) to a Navy
-- Yard at (60,11). The worker was less than four tiles from the
-- footprint. Keep ships, other classes and progressing sites intact.
for _, test in ipairs({
    {C.navy_yard, 61,15,1,true}, {C.navy_yard, 58,10,1,true},
    {C.navy_yard, 61,15,2,false}, {C.navy_yard, 61,18,1,false},
    {C.dock, 61,15,1,true}, {"s11_enterprise_aircraft_carrier",61,15,1,false},
}) do
    reset()
    local class,x,y,hp,retired = table.unpack(test)
    local b = site(403,class,60,11)
    local u = worker(1,x,y)
    for i=1,3 do
        step(i*30000)
        assert(P.send_crew(view,m,{u.id},ai.repair,b.id) == "ok")
        u.target, u.action = nil,"idle"
        if i == 3 then b.hp = hp end
        step(view.time + 4000)
        P.construct(view,m)
        assert((units[b.id] == nil) == (retired and i == 3))
    end
    assert(B.stalled_site(view,m,class,60,11) == retired)
    local other = class == C.navy_yard and C.dock or C.navy_yard
    assert(not B.stalled_site(view,m,other,60,11))
end
-- A defended tower may have only working gatherers nearby. Reserve
-- one healthy local worker, checking routes and existing assignments.
do
    local function post(id, x)
        local w = worker(id,x,50)
        w.hp, w.hp_max, w.action = 50, 50, "gather"
        return w
    end
    local function alarm()
        reset()
        m.dispatch={scouts={}}
        return site(300,require("classic_lua.tune").guard(m.cp),50,50,true)
    end
    local ferry = require("classic_lua.ferry")
    local target=alarm()
    local one,two,three,four=post(1,51),post(2,52),post(3,53),post(4,54)
    local five,helper=post(5,55),post(6,56)
    one.hp, two.inside, m.dispatch.scouts[3] = 20, 88, true
    ferry.busy_now[4] = true
    dispatch.claim_crew({5},"build",71)
    P.repair_tower(view,m,target)
    assert(#orders==1 and orders[1].id==6 and orders[1].target==300)
    assert(not dispatch.can_join(6,"garrison",71))
    ferry.busy_now[4] = nil
    step(22000)
    P.repair_tower(view,m,target)
    assert(#orders==1, "do not restart an active repair")
    units[6]=nil
    step(36000)
    P.repair_tower(view,m,target)
    five.action="idle"
    repair(view,m)
    assert(#orders==1, "no replacement under fire, including through routine maintenance")
    step(126000)
    P.repair_tower(view,m)
    assert(not m.tower_repair)
    repair(view,m)
    assert(#orders==2 and orders[2].id==5)

    target=alarm()
    local close=post(1,51)
    local far=post(2,59)
    route_safe=false
    P.repair_tower(view,m,target)
    assert(#orders==0)
    route_safe=true
    close.action, close.target="build",300
    step(12000)
    P.repair_tower(view,m,target)
    assert(#orders==0)
    units[1]=nil
    step(22000)
    P.repair_tower(view,m,target)
    assert(#orders==0, "nine tiles is too far for a gatherer")
    target.player=2
    step(32000)
    P.repair_tower(view,m)
    assert(not m.tower_repair and #orders==0)

    target=alarm()
    post(1,51)
    target.hp=91
    P.repair_tower(view,m,target)
    assert(not m.tower_repair)
    target.hp=19
    P.repair_tower(view,m,target)
    assert(#orders==0)
    target.hp=40
    step(15000)
    P.repair_tower(view,m,target)
    assert(#orders==1)
    step(16000)
    target.hp=100
    P.repair_tower(view,m)
    assert(not m.tower_repair)

    target=alarm()
    local w=worker(1,67,50)
    repair(view,m)
    assert(#orders==0,"do not send a repairer across the map")
    w.x=66
    step(18000)
    repair(view,m)
    assert(#orders==1 and orders[1].target==target.id)
end
print("Classic wall, field, port and drop-site builder safety checks passed")
