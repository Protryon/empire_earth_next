-- Run from the repository root. Optional first argument selects another walls.lua.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local view, memory, pieces, covered, danger, towers, runs, length
local orders, remembered, removed, gates, refused, sent, used, crew_class, checked
local town = {id=1, type=T.C.capitol, built=true, x=105, y=51}

local dispatch = require("classic_lua.dispatch")
function dispatch.wall_ready(m, x, y)
    local tile = x * 65536 + y
    assert(m == memory and not checked[tile], "repeated wall dispatch assessment")
    checked[tile] = true
    return covered(x, y)
end
package.loaded["classic_lua.units"] = {
    cost = function() return {} end,
}
package.loaded["classic_lua.build"] = {
    find_builder = function(m, x, y, class)
        if x ~= town.x or y ~= town.y then crew_class = class end
        return {id=10 + used}
    end,
    used = function() used = used + 1 end,
    remember_wall = function(m, ids, r)
        assert(m == memory and #ids == (length == 5 and 1 or 2) and r.ax == (length == 5 and 104 or 97))
        remembered = remembered + 1
    end,
}
local W = dofile(arg[1] or "data/ai/classic_lua/walls.lua")
package.loaded["classic_lua.walls"] = W
local P = require("classic_lua.purchasing")
P.can_afford = function() return true end

ai = {}
function ai.unit(id)
    if id == town.id then return town end
    return pieces[id]
end
function ai.units(f)
    if f.type == town.type then return {town.id} end
    local ids = {}
    if f.category == "building" then
        for id, b in pairs(pieces) do
            if (f.built == nil or f.built == b.built)
                    and (not f.near or b.x == f.near[1] and b.y == f.near[2]) then
                ids[#ids + 1] = id
            end
        end
        table.sort(ids)
    end
    return ids
end
function ai.memory() return towers end
function ai.class() return {range=600} end
function ai.players() return {{id=1, human=true}, {id=3, human=false}} end
function ai.route() return {} end
function ai.wall_line(ax, ay, bx, by)
    local line = {}
    local n = math.max(math.abs(bx - ax), math.abs(by - ay))
    for i = 0, n do
        line[#line + 1] = {ax + (bx - ax) * i // n, ay + (by - ay) * i // n}
    end
    return line
end
function ai.wall_stretches(ax, ay, bx, by)
    if runs[ay] == nil then return true, {} end
    local x = length <= 5 and 104 or 97
    return false, {{ax=x, ay=ay, bx=x+length-1, by=by, len=length, level=runs[ay]}}
end
function ai.enemy_near(x, y) return danger and x == danger.x and y == danger.y end
function ai.wall(ids, class, ax, ay, bx, by)
    assert(class == "wall" and ay == by)
    if length == 5 then
        assert(#ids == 1 and ax == 104 and bx == 108)
    else
        assert(#ids == 2 and ax == 97 and bx == 114)
    end
    orders[#orders + 1] = ay
    return "ok", "none", sent or #ids
end
function ai.delete(ids)
    if refused then return "refused", "limit", 0 end
    for _, id in ipairs(ids) do
        removed[#removed + 1] = id
        pieces[id] = nil
    end
    return "ok", "none", #ids
end
function ai.gate(class, x, y)
    assert(class == "gate" and x == 106 and y == 79)
    gates = gates + 1
    return "ok"
end

local function step(time)
    checked, view.time = {}, time
    R.begin_step(view)
    P.walls(view, memory)
end
local function start()
    view = {era=ERA.bronze, town_x=town.x, town_y=town.y,
        enemies={{player=1, town_x=105, town_y=110}}}
    memory = {t={behavior={drop_off_distance=6}}}
    R.sees_all = true
    pieces, towers, runs, crew_class, length = {}, {}, {[79]=true}, nil, 18
    covered, danger = function() return true end, nil
    orders, removed, remembered, gates, used, refused, sent = {}, {}, 0, 0, 0, false, nil
    step(0)
end
local function wall(id, x, hp, built)
    pieces[id] = {id=id, x=x, y=79, hp=hp, built=built or false, type="b_wall_bronze"}
end

-- A bounded search from the far waypoint can stop short of the
-- previous waypoint. Both survey sources need a continuous line,
-- including a partial segment immediately before a bend.
local function survey_gap(route)
    start()
    runs = {}
    local w = {queue={{unit=town.id, enemy=1}}}
    local fallback = ai.route
    if route then
        function ai.wall_route() return 47 end
        function ai.wall_route_result(q)
            assert(q == 47)
            return {{105,110}, {105,78}, {105,51}}
        end
        W.survey(view, memory, w, function() return false end)
    else
        function ai.route() return {{105,78}} end
    end
    function ai.wall_path(uid, bx, by, ax, ay)
        assert(uid == town.id and by > ay)
        if ay == 78 then return ai.wall_line(107, 86, bx, by) end
        return ai.wall_line(ax, ay, bx, by)
    end
    W.survey(view, memory, w, function() return false end)
    local way = assert(w.queue[1].way)
    assert(way[1][2] == 51 and way[#way][2] == 110)
    local kept = false
    for i = 2, #way do
        local a, b = way[i - 1], way[i]
        local step = math.max(math.abs(a[1]-b[1]), math.abs(a[2]-b[2]))
        assert(step == 1, "gap between wall survey segments")
        if b[1] == 107 and b[2] == 86 then kept = true end
    end
    assert(kept, "discarded the usable part of the route")
    ai.wall_path, ai.wall_route, ai.wall_route_result, ai.route = nil, nil, nil, fallback
end
survey_gap(false)
survey_gap(true)

-- A quiet frontier still needs a military presence. Neither endpoint
-- alone is proof that the crew can safely extend the wall.
start()
covered = function(x) return x ~= 105 end
step(30000)
assert(#orders == 0 and used == 0 and memory.walls.plan == nil, "dispatched an unguarded wall")

-- A defended alternative on the same approach remains eligible.
start()
runs[80] = true
danger = {x=114, y=79}
step(30000)
assert(#orders == 1 and orders[1] == 80 and remembered == 1)
assert(crew_class == "b_wall_bronze", "wall crew bypassed builder safety")

-- The original line ran beside a bronze tower at (96,82). Its
-- remembered range matters even before the crew reports a hit.
start()
towers = {{id=300, type="b_guard_tower_bronze", x=96, y=82}}
step(30000)
assert(#orders == 0 and used == 0)

-- A recent attack or a still-active sighting can also veto a site.
-- Recheck when the warning expires, including the warning stored in memory.
start()
R.state(memory).danger = {{x=105, y=79, t=25000}}
step(30000)
assert(#orders == 0)
memory.rm.danger = nil
memory.worker_towers = {{x=96, y=82, radius=7, until_ms=90000}}
step(60000)
assert(#orders == 0)
step(90000)
assert(#orders == 1)

local function pending_alternatives()
    local queue = memory.walls.queue
    return #(queue[#queue] and queue[#queue].runs or {})
end

-- At width 20, both neighboring pairs used to prefer the shorter
-- crossing while the extreme pair preferred the nearer one. With a
-- shared distance band the answer is independent of input order.
do
    local function upvalue(fn, name)
        for i = 1, math.huge do
            local k, value = debug.getupvalue(fn, i)
            assert(k, name)
            if k == name then return value end
        end
    end
    local rank = upvalue(upvalue(W.survey, "plan_wall"), "rank_runs")
    local function run(y, half)
        return {ax=105-half, bx=105+half, ay=y, by=y, len=2*half+1}
    end
    local a, b, c = run(82,8), run(85,6), run(88,4)
    for _, list in ipairs({{a,b,c}, {a,c,b}, {b,a,c}, {b,c,a}, {c,b,a}, {c,a,b}}) do
        rank(list, 105,51,20)
        assert(list[1] == b and list[2] == a and list[3] == c)
    end
end

-- A crossing between two shores can fit a wall with no room for
-- a gate. A fallback also needs five consecutive level tiles.
for _, n in ipairs({2, 4, 18}) do
    start()
    length, runs[79] = n, false
    step(30000)
    assert(pending_alternatives() == 0, "kept a crossing that cannot take a gate")
    for i = 2, 9 do step(i * 30000) end
    assert(#orders == 0 and used == 0 and pending_alternatives() == 0, "closed the town's own crossing")
end

start()
length = 5
step(30000)
assert(#orders == 1 and remembered == 1, "five level tiles can take a gate")

-- Near a resource center, a level route is a fallback. It must
-- not survive a lost front, and remains viable after recovery.
start()
R.state(memory).centres = {{x=104, y=79}}
step(30000)
assert(pending_alternatives() == 1)
covered = function() return false end
for i = 2, 9 do step(i * 30000) end
assert(#orders == 0 and pending_alternatives() == 0)
covered = function() return true end
for i = 10, 18 do step(i * 30000) end
assert(#orders == 1 and orders[1] == 79)

-- A line near a resource can still be safe when the preferred stretch
-- beside it is under attack. Do not discard it until a crew commits.
start()
R.state(memory).centres = {{x=104,y=75}}
runs[80] = true
danger = {x=114,y=80}
for i=1,9 do step(i*30000) end
assert(#orders == 1 and orders[1] == 79, "lost a safe alternative to an unsafe preferred line")

-- A building placed during the survey can close the old crossing.
start()
R.state(memory).centres = {{x=104,y=75}}
step(30000)
assert(pending_alternatives() == 1)
runs[79] = nil
for i=2,9 do step(i*30000) end
assert(#orders == 0 and pending_alternatives() == 0)

-- An interrupted plan keeps both its progress and its alternatives.
-- A new route to another enemy starts at its own first width.
start()
R.state(memory).centres = {{x=104,y=75}}
for i=1,3 do step(i*30000) end
local queue = memory.walls.queue
local pending = queue[#queue]
assert(pending.size == 4 and #pending.runs == 1)
view.enemies[2] = {player=2,town_x=105,town_y=91}
queue[#queue+1] = {unit=1,enemy=2}
step(120000)
assert(queue[#queue].size == 2 and pending_alternatives() == 0)
for i=5,12 do step(i*30000) end
assert(#orders == 0 and queue[#queue] == pending and pending.size == 4)
for i=13,18 do step(i*30000) end
assert(#orders == 1 and orders[1] == 79)

-- If fighting shifts after placement, a replacement worker at the far
-- end must not walk through the threatened end. Other walls still work.
start()
step(30000)
assert(remembered == 1 and memory.walls.plan)
wall(31, 97, 1, true)
wall(32, 98, 80)
wall(33, 99, 1)
wall(34, 114, 1)
wall(35, 115, 1)
pieces[34].type = "b_wall_middle"
pieces[36] = {id=36, type="b_guard_tower_bronze", hp=1, x=103, y=79, built=false}
danger = {x=97, y=79}
step(35000)
assert(not W.safe_site(memory, 114, 79) and W.safe_site(memory, 115, 79))
step(94000)
assert(#removed == 0 and memory.walls.plan)
danger = nil
step(95000)
assert(W.safe_site(memory, 114, 79) and #removed == 0)
covered = function() return false end
step(96000)
step(155999)
assert(#removed == 0)
refused = true
step(156000)
assert(memory.walls.plan and #removed == 0)
refused = false
step(157000)
assert(table.concat(removed, ",") == "33,34" and not memory.walls.plan and gates == 0)
assert(memory.walls.next_time > view.time)

-- If a partially admitted delete releases only the first foundation,
-- the planner must account for the remaining one before moving on.
start()
step(30000)
wall(41, 97, 1)
wall(42, 114, 1)
covered = function() return false end
step(31000)
local delete = ai.delete
ai.delete = function(ids) return delete({ids[1]}) end
step(91000)
assert(memory.walls.plan and #removed == 1)
step(92000)
assert(not memory.walls.plan and table.concat(removed, ",") == "41,42")
ai.delete = delete

-- Even when no enemy is visible a blocked approach can keep an
-- untouched line open for the rest of the game. Reward actual work.
start()
step(30000)
wall(51, 97, 1)
wall(52, 98, 50)
step(31000)
pieces[52].hp = 51
step(210000)
step(389999)
assert(memory.walls.plan and #removed == 0)
checked, view.time = {}, 390000
R.begin_step(view)
assert(W.safe_site(memory,97,79))
P.walls(view, memory)
assert(not W.safe_site(memory,97,79))
assert(not memory.walls.plan and #removed == 1 and removed[1] == 51)
step(391000)
assert(not W.safe_site(memory,97,79) and W.safe_site(memory,99,78))
step(570000)
assert(W.safe_site(memory,97,79))

-- A rejected delete gets bounded retries. Preserve a started wall.
start()
step(30000)
wall(53, 97, 1)
wall(54, 98, 67)
refused = true
covered = function() return false end
step(31000)
step(91000)
step(92000)
assert(memory.walls.plan)
step(93000)
assert(not memory.walls.plan and #removed == 0 and pieces[54].hp == 67)

-- Accepted partial crews cannot be attributed to particular workers.
-- Completion still opens the gate in the middle of the wall.
start()
sent = 1
step(30000)
assert(#orders == 1 and remembered == 0)
for x = 97, 114 do wall(x, x, 500, true) end
step(31000)
assert(gates == 1 and not memory.walls.plan and #removed == 0)
print("Classic wall planning and retirement checks passed")
