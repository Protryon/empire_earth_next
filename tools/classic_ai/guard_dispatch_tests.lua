-- Exercise town aid through the real group controller and anti-siege
-- orders through the militia's ordinary entry point.
package.path = "data/ai/?.lua;" .. package.path
local base = arg[1] or "data/ai/classic_lua"
local A = dofile(base .. "/army.lua")
local M = dofile(base .. "/militia.lua")
local G = require("lib.groups")
local R = require("classic_lua.resource")
local ERA = require("lib.era")

local function binding(fn, name)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        assert(key, name)
        if key == name then return value end
    end
end
local deploy = A.step
for _, name in ipairs({"defense", "update_packages", "gather", "deploy"}) do
    deploy = binding(deploy, name)
end

local classes = {
    spear = {domain="land", family=8, ai_kind=6},
    gunner = {domain="land", family=7, ai_kind=4},
    rider = {domain="land", family=15, ai_kind=4},
    gun = {domain="land", family=10, ai_kind=20},
    tower = {attack=20, range=700},
}
local view, memory, units, remembered, orders
local function add(id, kind, x, y, range, player)
    local u = {id=id, player=player or 1, x=x, y=y, type=kind, category=kind=="tower" and "building" or "soldier",
        speed=60, range=range, hp=100, attack=20, action="idle"}
    units[id] = u
    return u
end
local function within(q, u)
    local a = q.near
    return not a or R.d2(u.x, u.y, a[1], a[2]) <= a[3]^2
end
local function select_units(q, player)
    local ids = {}
    for id, u in pairs(units) do
        if u.player == player and (not q.category or q.category == u.category)
                and (not q.armed or u.attack > 0) and within(q, u) then ids[#ids+1] = id end
    end
    table.sort(ids)
    return ids
end
ai = {
    time = function() return view.time end,
    me = function() return 1 end,
    keys = function(t)
        local keys = {}
        for k in pairs(t) do keys[#keys+1] = k end
        table.sort(keys)
        return keys
    end,
    seen = function(q) assert(q.enemy) return select_units(q, 2) end,
    units = function(q) return select_units(q, 1) end,
    unit = function(id) return units[id] end,
    get = function(ids, fields)
        local cols = {}
        for _, f in ipairs(fields) do
            cols[f] = {}
            for i, id in ipairs(ids) do cols[f][i] = units[id] and units[id][f] end
        end
        return cols
    end,
    memory = function(q)
        assert(q.buildings)
        return remembered and within(q, remembered) and {remembered} or {}
    end,
    class = function(kind) return assert(classes[kind]) end,
    reach = function() return true end,
    can_hurt = function() return true end,
    attack = function(ids, target)
        orders[#orders+1] = table.concat(ids, ",") .. ">" .. target
        return "ok", nil, #ids
    end,
    move = function(ids, x, y) orders[#orders+1] = "move " .. x .. "," .. y end,
}

local town = {id=1, l=95, r=125, t=45, b=78}
local exposed = {x=97, y=78}
local function patrol(n)
    view = {time=3576440, town_x=110, town_y=60, era=ERA.copper}
    units, remembered, orders = {}, nil, {}
    memory = {me=1, army={}, t={}}
    R.begin_step(view)
    local g = G.create(memory.army, {role="army", task="defend", x=105, y=63, radius=12})
    g.state, g.phase, g.mission, g.cx, g.cy = "arrived", "task", 3, 105, 58
    for i = 1, n or 5 do
        add(i, i <= 3 and "spear" or "gunner", 105, 58, i <= 3 and 100 or 500)
        g.units[i] = i
    end
    add(90, "tower", 96, 82, 700, 2)
    return g
end
local function dispatch(g, threats)
    deploy(view, memory, {town=town.id, groups={g.id}}, town, threats or {exposed})
    return g.combat
end

-- The tower is within the proposed post's search circle regardless
-- of whether any soldier has actually reached the post yet.
local g = patrol()
dispatch(g)
G.step(view, memory.army, nil, true)
assert(#orders == 0 and g.x == 105 and not g.combat, "the reserve must not attack a tower from across town")
remembered, units[90] = units[90], nil
assert(not dispatch(g), "remember a tower out of sight")
assert(dispatch(g, {exposed, {x=124, y=51}}) and g.x == 124, "use an uncovered threat point")
g = patrol()
units[90] = nil
assert(dispatch(g) and g.x == 97 and g.radius == 18)
g = patrol()
units[5].type, units[5].inside = "gun", 800
assert(not dispatch(g), "a carried engine cannot help")
units[5].inside, units[5].player = nil, 2
assert(not dispatch(g), "nor can a converted one")
units[5].player = 1
assert(dispatch(g), "the guard can advance with its own engine")
g = patrol(17)
assert(dispatch(g), "leave a full army in charge")
g = patrol()
units[90].x, units[90].y = 111, 64
assert(dispatch(g, {{x=110, y=68}}), "answer attacks on the town itself")
g = patrol()
g.phase = "wait"
assert(not dispatch(g) and g.phase == "wait")

local function siege(escorts)
    view = {time=0, town_x=47, town_y=51, era=ERA.imperial, epoch=7}
    units, remembered, orders = {}, nil, {}
    memory = {me=1, army={}, t={}}
    add(90, "gun", 67, 46, 1200, 2)
    for i = 1, escorts do add(100+i, "gunner", 65, 44+i%5, 600, 2) end
    add(1, "gunner", 50, 46, 500)
end
local function respond()
    orders = {}
    R.begin_step(view)
    M.counter_siege(view, memory)
    view.time = view.time + 3000
    return table.concat(orders, " ")
end

-- A replacement crosses the same kill zone on each check. Leave it
-- with its group unless it can fire or a nearby riding party can go.
siege(17)
assert(respond() == "" and not memory.militia and not memory.siege_last)
add(2, "rider", 58, 46, 100)
assert(respond() == "", "a lone rider must not charge through the screen")
add(3, "gunner", 61, 46, 500)
assert(respond() == "3>90" and not memory.militia.fight[2], "allow a shot one step away")
units[3].action, units[3].target = "attack", 90
add(4, "rider", 57, 46, 100)
assert(respond() == "2,4>90" and memory.militia.fight[3] > view.time, "keep a live shot and send both riders")
units[4].inside = 91
assert(respond() == "" and memory.militia.fight[3] > view.time, "do not reissue or replace the live shot")
siege(17)
memory.siege_blocked = {id=90, hp=100, retry=30000}
assert(respond() == "", "a blocked gun cannot draw a distant shooter through the screen either")
units[1].x = 62
assert(respond() == "1>90")
siege(17)
for i = 2, 6 do add(i, "gunner", 62, 46, 500) end
for i = 7, 8 do add(i, "rider", 58, 46, 100) end
assert(respond() == "2,3,4,5,6>90", "a single spare slot must not split the riding party")
units[6].inside = 92
assert(respond() == "2,3,4,5,7,8>90", "at most six can respond together")

-- Preserve the usual response against an exposed weapon, a light
-- escort, a short-range ram and a screen the defenders already match.
siege(0)
assert(respond() == "1>90")
siege(3)
assert(respond() == "1>90")
add(104, "gunner", 72, 46, 600, 2)
assert(respond() == "", "also count a visible escort outside the town search")
units[104].inside = 99
assert(respond() == "1>90")
siege(8)
units[90].range = 130
assert(respond() == "1>90")
siege(4)
for i = 2, 5 do
    local u = add(i, "spear", 60, 45, 100)
    u.action, u.target = "attack", 101
end
assert(respond() == "1>90")
print("Classic town guard dispatch checks passed")
