-- Reproduce the orders from Continental 51 and 50 without a simulator.
local root = arg[1] or "data/ai"
package.path = root .. "/?.lua;data/ai/?.lua;" .. package.path
local G = require("lib.groups")
local A = require("classic_lua.army")
local R = require("classic_lua.resource")
local update = A.update_groups

local view = {time=100000, town_x=37, town_y=71, enemies={{player=3, town_x=61, town_y=52}}}
local ship = {id=1, player=1, type="ship", category="ship", x=24, y=46, hp=250, attack=12, action="idle"}
local moved, category
ai = {
    me=function() return 1 end,
    keys=function(t)
        local keys = {}
        for k in pairs(t) do keys[#keys + 1] = k end
        table.sort(keys)
        return keys
    end,
    time=function() return view.time end,
    unit=function(id) assert(id == 1) return ship end,
    take=function() end,
    get=function(ids, fields)
        local cols = {}
        for _, field in ipairs(fields) do cols[field] = {} end
        for i, id in ipairs(ids) do
            local u = ai.unit(id)
            if u then
                for _, field in ipairs(fields) do cols[field][i] = u[field] end
            end
        end
        return cols
    end,
    seen=function() return {} end,
    memory=function() return {} end,
    move=function(ids, x, y, opts)
        assert(#ids == 1 and ids[1] == ship.id)
        moved = {x=x, y=y, forced=opts.forced}
    end,
    random=function(lo, hi) return hi end,
    area=function(x, y)
        if x == 40 and y == 40 then return {id=3, category=1} end
        return {id=7, category=category}
    end,
    area_point=function(body) assert(body == 7) return 32, 82 end,
}
require("classic_lua.sea").fishing_place = function() end

local function group(kind)
    ship.x, ship.y, moved = 24, 46, nil
    local mem = {}
    local g = G.create(mem, {task="defend", role="army", x=view.town_x, y=view.town_y})
    g.sea, g.sub, g.spaceship = kind ~= "land", kind == "sub", kind == "spaceship"
    g.phase, g.phase_t, g.slots, g.enemy, g.mission = "wait", view.time, {}, 3, 0
    category = g.spaceship and 4 or 2
    G.add(mem, g, {1})
    return mem, g
end

for _, kind in ipairs({"ship", "sub", "spaceship"}) do
    local mem, g = group(kind)
    -- The home town is inland. Rally at a real member of the fleet.
    assert(moved.forced and g.x == ship.x and g.y == ship.y)
    G.step(view, mem)
    assert(g.state == "arrived")
    local memory = {army=mem, t={largest_sea=8}}
    R.begin_step{time=view.time}
    update(view, memory)
    assert(g.phase == "gather")
    update(view, memory)
    assert(g.phase == "task" and g.x == 32 and g.y == 82, "ready fleet waited for the town")

    -- The 14-tile point between these water tiles is on land.
    for _, task in ipairs({"defend", "attack"}) do
        moved, g.task, g.way_t = nil, task, 0
        g.state = "fighting"
        G.step(view, mem)
        assert(g.state == "moving", "finished combat must not reset the waypoint timer each step")
        assert(moved.x == 32 and moved.y == 82 and not moved.forced, kind)
        moved = nil
        G.step(view, mem)
        assert(not moved, "reissued the same order too soon")
    end
    -- The attack task has reached its point. Return control to the
    -- fleet planner rather than advancing on the last known inland town.
    ship.x, ship.y, g.target = 32, 82, 3
    G.step(view, mem)
    assert(g.state == "arrived" and not moved and g.x == 32 and g.y == 82)
    -- The average position of a spread-out fleet can fall on a planet
    -- or island. A real member still supplies the correct area.
    g.cx, g.cy = 40, 40
    update(view, memory)
    assert(g.task == "defend" and g.state == "moving")
    if g.spaceship then
        local point = ai.area_point
        ai.area_point = function() return nil end
        g.task, g.state = "attack", "arrived"
        update(view, memory)
        assert(g.x == ship.x and g.y == ship.y, "a space fleet must never rally on water")
        ai.area_point = point
    end
end

do
    local mem, g = group("land")
    assert(g.x == view.town_x and g.y == view.town_y)
    moved, g.task, g.target, g.x, g.y = nil, "attack", 3, 32, 82
    G.step(view, mem)
    assert(moved.x == 27 and moved.y == 60, "land attacks keep their short legs")
    ship.x, ship.y = 32, 82
    G.step(view, mem)
    assert(g.x == 61 and g.y == 52, "land attacks continue to town")
end

-- A random patrol gets one more check while making progress. A stopped
-- patrol still hands control back to the fleet planner.
for _, kind in ipairs({"ship", "spaceship"}) do
    local mem, g = group(kind)
    local memory = {army=mem, t={largest_sea=8}}
    R.begin_step{time=view.time}
    G.step(view, mem)
    update(view, memory)
    update(view, memory)
    assert(g.phase == "task" and g.patrol_left == 36)
    local started = g.task_t
    view.time = g.task_check
    g.state, g.cx, g.cy = "moving", 24, 54
    update(view, memory)
    assert(g.task_t == started and g.task_check == view.time + 30000 and g.patrol_left == 28)
    view.time = g.task_check
    update(view, memory)
    assert(g.task_t == view.time, "a stalled patrol must still be reviewed")
end

-- The counter mission holds a fixed guard post. A patrol of open
-- water is temporary even when a counter group drew the assignment.
for _, kind in ipairs({"ship", "sub", "land", "spaceship"}) do
    local mem, g = group(kind)
    local memory = {army=mem, t={largest_sea=8}}
    R.begin_step{time=view.time}
    g.phase, g.mission, g.state = "task", 3, "arrived"
    g.cx, g.cy, g.x, g.y = 24, 46, 24, 46
    g.task_t, g.task_check = view.time - 60000, view.time
    local post = g.task_t
    update(view, memory)
    assert(g.task_t == post, "keep a real defense post")
    if g.sea then
        g.patrol_left = 17
        g.state = "fighting"
        update(view, memory)
        assert(g.task_t == post, "finish the fight")
        g.state, g.task_check = "arrived", view.time + 1
        update(view, memory)
        assert(g.task_t == post, "wait for the existing review")
        view.time = g.task_check
        update(view, memory)
        if kind == "spaceship" then
            assert(g.task_t == post)
        else
            assert(g.task_t == view.time and g.x == 32 and g.y == 82)
            assert(g.patrol_left == 36 and g.state == "moving")
        end
    end
end

-- A landing has separate positions for troops and transports. The
-- escort heads to the water, and cannot be diverted inland by a flare.
do
    local mem, g = group("ship")
    g.phase = "task"
    local memory = {army=mem, t={behavior={citizen_percentage_k=500}}}
    R.begin_step{time=view.time}
    view.population_cap = 100
    ai.players = function() return {{id=3, enemy=true}} end
    A.attack_at(view, memory, 40, 40, {sea=true, water_x=39, water_y=40, why="cover"})
    assert(g.x == 39 and g.y == 40 and g.task == "attack")
    A.attack_at(view, memory, 40, 40, {sea=true, why="flare"})
    assert(g.x == 39 and g.y == 40)
    view.population_cap = 1
    g.cx, g.cy = 39, 40
    A.attack_at(view, memory, 40, 40, {sea=true, why="flare"})
    assert(g.x == 39 and g.y == 40, "a busy fleet must also reject an inland diversion")
end

-- A second member may already be busy. Its lack of a group target
-- must not cancel the first ship's same-step attack on a shore unit.
do
    local mem, g = group("ship")
    g.units[2], g.state, g.phase, g.task = 2, "moving", "task", "attack"
    local peer = {id=2, player=1, type="ship", category="ship", x=25, y=46, hp=250, action="idle"}
    local foe = {id=3, type="archer", category="soldier", x=26, y=46, hp=100, attack=12}
    local unit, seen = ai.unit, ai.seen
    ai.unit = function(id) return ({ship, peer, foe})[id] end
    ai.seen = function(filter) return filter.near and {foe.id} or {} end
    local attacked
    ai.attack = function(ids, target)
        assert(#ids == 1 and ids[1] == ship.id and target == foe.id)
        attacked = true
    end
    moved, G.committed[peer.id] = nil, true
    G.step(view, mem)
    assert(attacked and not moved, "shore fire was overwritten with a move onto land")
    G.committed[peer.id], ai.unit, ai.seen = nil, unit, seen
end

-- A group waiting for reinforcements should leave room to launch them.
for _, kind in ipairs({"ship", "spaceship"}) do
    local mem, g = group(kind)
    local memory = {army=mem, t={}}
    local dock = {id=2, type=g.spaceship and "b_space_dock" or "b_dock", x=27, y=46}
    local unit, area = ai.unit, ai.area
    ai.units = function(filter) assert(filter.category == "building") return {2} end
    ai.unit = function(id) return id == 2 and dock or unit(id) end
    ai.area = function(x, y)
        if x == ship.x and y <= ship.y then return area(x, y) end
        return {id=8, category=category}
    end
    R.begin_step{time=view.time}
    g.slots = {"ship"}
    G.step(view, mem)
    moved = nil
    update(view, memory)
    G.step(view, mem)
    assert(g.phase == "wait" and moved and moved.x == 24 and moved.y == 38)
    ai.unit, ai.area = unit, area
end
