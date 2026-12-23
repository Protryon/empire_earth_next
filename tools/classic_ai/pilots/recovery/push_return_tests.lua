-- Run against a prepared turncopper army.lua or the installed rule.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local G = require("lib.groups")
local army = dofile(assert(arg[1]))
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
        assert(ty == 50 and opts.avoid == 13)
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
    local straight = opts[3]
    mem, g = ready(opts[1], opts[2], 364)
    judge(view, mem)
    assert(g.task == "retreat" and g.x == 20 and g.y == 50)
    G.step(view, mem.army)
    assert(order)
    if straight then
        assert(routes == 0 and order[1] == 52 and order[2] == 50, "take a short leg toward home")
    else
        assert(routes == 1 and order[1] == 66 and order[2] == 64, "preserve route outside scope")
    end
    view.time, unit.x, order = view.time + G.MOVE_MS, 21, nil
    G.step(view, mem.army)
    assert(not order and g.task == "defend" and g.state == "arrived")
end
print("Checked town attack orders, forced return, era, deathmatch and arrival")
