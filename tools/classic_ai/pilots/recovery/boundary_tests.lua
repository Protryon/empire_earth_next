-- Two different experiments use the same guard and retreat fixtures.
package.path = "data/ai/?.lua;" .. package.path
local function get(fn, name)
    for i = 1, math.huge do
        local k, v = debug.getupvalue(fn, i)
        assert(k, name)
        if k == name then return v, i end
    end
end
local guard = dofile(assert(arg[1]))
local step = get(guard.step, "group_step")
local own = {id=2, player=2, category="soldier", x=42, y=41, type="inf", hp=80, attack=9, range=300}
local outside = {id=3, player=1, category="soldier", x=43, y=41, type="inf", hp=200, attack=10}
local inside = {id=4, player=1, category="soldier", x=40, y=41, type="inf", hp=40, attack=9}
local view = {time=15000, town_x=30, town_y=41, claim_range=12}
local seen, target, stopped, move
local worker
ai = {
    me=function() return 2 end,
    units=function(q)
        assert(arg[3] == "nearhand" and q.category == "citizen" and q.limit == 1)
        local x, y, r = table.unpack(q.near)
        assert(x == outside.x and y == outside.y)
        return worker and (worker.x-x)^2+(worker.y-y)^2 <= r^2 and {worker.id} or {}
    end,
    time=function() return view.time end,
    seen=function() return seen end,
    memory=function() return {} end,
    unit=function(id) return ({[2]=own,[3]=outside,[4]=inside})[id] end,
    keys=function(t)
        local ids = {}
        for id in pairs(t) do ids[#ids+1] = id end
        table.sort(ids)
        return ids
    end,
    stop=function(ids) assert(ids[1] == 2) stopped = true end,
    attack=function(ids, id) assert(ids[1] == 2) target = id end,
    move=function(ids, x, y, args) assert(ids[1] == 2) move = {x=x, y=y, forced=args.forced} end,
}
local function group()
    return {id=9, task="defend", role="army", target=1, x=41, y=41, home_x=10, home_y=41, units={2},
            state="moving", state_t=0, way_t=0, radius=12, aims={}}
end
local function check(g, enabled, expected)
    target, stopped, move = nil, nil, nil
    step(g, view, {}, enabled)
    assert(g.aims[2] == expected and target == expected, tostring(expected) .. "/" .. tostring(target))
end
seen = {3,4}
check(group(), true, 4)
check(group(), false, 3)
local g = group()
g.role = "pool"
check(g, true, 4)
g = group()
g.task = "attack"
check(g, true, 3)
g = group()
g.x = 43 -- Outpost even if the soldiers themselves are inside.
check(g, true, 3)
g.x = 42 -- A post exactly on the boundary is inside.
check(g, true, 4)
view.claim_range = nil
check(group(), true, 3)
view.claim_range = 12
g = group()
g.role = "raid"
check(g, true, 3)
seen = {3}
outside.x = 42
check(group(), true, 3)
outside.x = 43
g = group()
g.aims[2] = 3
own.action, own.target = "attack", 3
check(g, true, nil)
assert(stopped and not move)
g = group()
g.aims[2] = 3
own.target = 4
check(g, true, nil)
assert(not stopped)
own.action, own.target = nil, nil
if arg[3] == "nearhand" then
    worker = {id=7, x=46, y=41}
    check(group(), true, 3)
    worker.x = 47
    check(group(), true, nil)
    outside.range = 400
    check(group(), true, 3)
    g = group()
    g.aims[2] = 3
    own.action, own.target = "attack", 3
    target, stopped = nil, nil
    step(g, view, {}, true)
    assert(not stopped and g.aims[2] == 3)
    own.action, own.target = nil, nil
    outside.attack = 0
    check(group(), true, nil)
    outside.range, outside.attack, worker = nil, 10, nil
end

local raid = dofile(assert(arg[2]))
local leave = get(raid.step, "group_step")
local march = get(leave, "move")
local _, index = get(march, "routed")
-- Put a known detour at right angles to the route home.
debug.setupvalue(march, index, function() return 42, 71 end)
local function flee(role, same, enabled, direct)
    local r = group()
    r.role, r.task, r.route, r.same_land = role, "raid", true, same
    move = nil
    leave(r, view, {}, enabled)
    assert(r.task == "retreat" and move.forced)
    if direct then
        assert(move.x == own.x-raid.LEG and move.y == own.y)
    else
        assert(move.x == own.x and move.y == own.y+raid.LEG)
    end
    view.time = view.time + raid.MOVE_MS
    move = nil
    leave(r, view, {}, enabled)
    assert(move.x == own.x and move.y == own.y+raid.LEG and move.forced)
end
flee("raid", true, true, true)
flee("raid", true, false, false)
flee("raid", false, true, false)
flee("army", true, true, false)
print("Verified home and outpost targets, active orders and both raid moves")
