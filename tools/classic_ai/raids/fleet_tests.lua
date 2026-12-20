-- Reproduce the orders from Continental 51 and 50 without a simulator.
local root = arg[1] or "data/ai"
package.path = root .. "/?.lua;data/ai/?.lua;" .. package.path
local G = require("lib.groups")
local A = require("classic_lua.army")
local R = require("classic_lua.resource")
local update
for i = 1, 100 do
    local name, f = debug.getupvalue(A.step, i)
    if name == "update_groups" then update = f break end
end
assert(update)

local view = {time=100000, town_x=37, town_y=71, enemies={{player=3, town_x=61, town_y=52}}}
local ship = {id=1, type="ship", category="ship", x=24, y=46, hp=250, attack=12, action="idle"}
local moved, category
ai = {
    keys=function(t)
        local keys = {}
        for k in pairs(t) do keys[#keys + 1] = k end
        table.sort(keys)
        return keys
    end,
    time=function() return view.time end,
    unit=function(id) assert(id == 1) return ship end,
    take=function() end,
    get=function() return {} end,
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
