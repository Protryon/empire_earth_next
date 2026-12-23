-- Pass the group's module for the deadline tests and "stall" as
-- a third argument when normal retreats keep their outward route rule.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
if arg[2] then package.loaded["lib.groups"] = dofile(arg[2]) end
local G = require("lib.groups")
local army = dofile(assert(arg[1]))
local stall = arg[3] == "stall"
local function lookup(fn, key)
    for i = 1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, key)
        if name == key then return value end
    end
end
local judge = lookup(army.step, "push_step")
local view, unit, order, routes
ai = {
    keys = function(t)
        local ids = {}
        for id in pairs(t) do ids[#ids + 1] = id end
        table.sort(ids)
        return ids
    end,
    me = function() return 1 end,
    time = function() return view.time end,
    seen = function() return {} end,
    unit = function(id) assert(id == 1); return unit end,
    get = dofile("tools/classic_ai/unit_columns.lua"),
    route = function(x, y, tx, ty, opts)
        routes = routes + 1
        assert((ty == 50 or ty == 82) and opts.avoid == 13)
        return {{x, y + 26}}
    end,
    move = function(ids, x, y, opts)
        assert(not order and #ids == 1 and ids[1] == 1 and opts.forced)
        order = {x, y}
    end,
}
local function ready(era, dm, strength)
    order, routes = nil, 0
    view = {time=1000000, era=era, town_x=20, town_y=50, claim_range=25}
    local mem = {army={}, t={deathmatch=dm}}
    local g = G.create(mem.army, {task="push", role="push", target=2, x=99, y=50,
                                    home_x=view.town_x, home_y=view.town_y})
    unit = {id=1, player=1, category="soldier", type="spearman", action="idle",
            x=66, y=50, hp=52, attack=7}
    G.committed = {}
    g.units, g.route, g.route_avoid = {1}, true, 13
    g.state, g.cx, g.cy = "moving", unit.x, unit.y
    g.push_n, g.push_sent, g.push_str, g.strength = 3, view.time - 30000, 1000, strength
    return mem, g
end

local mem, g = ready(ERA.copper, false, 900)
judge(view, mem)
assert(g.task == "push" and g.route and not order, "preserve outward waypoints")
for _, opts in ipairs({
    {ERA.stone, false, false},
    {ERA.copper, false, true},
    {ERA.bronze, false, true},
    {ERA.bronze, true, false},
}) do
    local eligible = opts[3]
    mem, g = ready(opts[1], opts[2], 364)
    judge(view, mem)
    assert(g.task == "retreat" and g.x == 20 and g.y == 50)
    G.step(view, mem.army)
    assert(order)
    if eligible and not stall then
        assert(routes == 0 and order[1] == 52 and order[2] == 50, "take a short leg toward home")
    else
        assert(routes == 1 and order[1] == 66 and order[2] == 64, "preserve normal return route")
    end
    if eligible and arg[2] then
        assert(g.direct_home_t == view.time + 180000)
        view.time, order = g.direct_home_t - 1, nil
        G.step(view, mem.army)
        assert(order and order[1] == (stall and 66 or 52))
        local before = routes
        view.time, order = g.direct_home_t, nil
        G.step(view, mem.army)
        assert(order and order[1] == 20 and order[2] == 50, "pass the final destination")
        assert(routes == before)
    elseif not eligible then
        assert(not g.direct_home_t)
        view.time, order = view.time + 180000, nil
        G.step(view, mem.army)
        assert(routes == 2 and order[1] == 66 and order[2] == 64)
    end
    view.time, unit.x, order = view.time + G.MOVE_MS, 21, nil
    G.step(view, mem.army)
    assert(not order and g.task == "defend" and g.state == "arrived")
end
print("Checked town attack orders, forced return, era, deathmatch and arrival")
if not arg[2] then return end

-- On 952, 41 soldiers at (1911/41,3036/41) were within eight
-- tiles of (47,82). The integer center (46,74) was outside.
local function formation(offset, delay, carried, expected)
    mem, g = ready(ERA.bronze, false, 364)
    judge(view, mem)
    g.x, g.y = 47, 82
    view.time = g.direct_home_t + delay
    local units = {}
    for i = 1, 41 do
        g.units[i] = i
        units[i] = {id=i, player=1, x=46+(i<=25 and 1 or 0), y=74+(i<=2 and 1 or 0)+offset,
                    hp=52, attack=7, inside=carried and 910 or nil}
    end
    g.units[42], g.units[43], g.units[44] = 42, 43, 44
    units[42] = {id=42, player=1, x=0, y=0, hp=52, inside=910}
    units[43] = {id=43, player=2, x=0, y=0, hp=52}
    ai.unit = function(id) return units[id] end
    ai.move = function(_, x, y, opts) assert(opts.forced); order = {x, y} end
    G.step(view, mem.army)
    assert(#g.units == 42 and g.lost == 2)
    assert(g.task == expected, "only resolve a stalled return inside the arrival radius")
    assert((order ~= nil) == (expected == "retreat" and not carried))
end
formation(0, -1, false, "retreat")
formation(0, 0, false, "defend")
formation(-1, 0, false, "retreat")
formation(0, 0, true, "retreat")
formation(1, -1, false, "defend")
print("Checked the return deadline, near miss, carried units, conversions and exact center")
