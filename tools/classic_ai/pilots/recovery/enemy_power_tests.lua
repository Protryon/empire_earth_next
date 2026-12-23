-- Use a real town attack decision. Pass the overlay's army.lua path.
package.path = "data/ai/?.lua;" .. package.path
local G = require("lib.groups")
local ERA = require("lib.era")
local function upvalue(fn, key)
    for i = 1, math.huge do
        local name, v = debug.getupvalue(fn, i)
        assert(name, "missing " .. key)
        if name == key then return v end
    end
end
local push = upvalue(dofile(assert(arg[1])).step, "push_step")

local function run(opts)
    local era = opts.era or ERA.copper
    local view = {time = 4900000, era = era, epoch = era, town_x = 30, town_y = 40, citizens = 100,
                  threat_strength = 0, enemies = {{player = 2, epoch = era, town_x = 80, town_y = 40,
                  seen_strength = opts.floor}}}
    local us = {}
    for i = 1, 24 do
        us[i] = {id = i, hp = 100, attack = 5, x = 30, y = 42, category = "soldier",
                 player = 1, held = "lua", type = "inf02_spearman"}
    end
    -- The first and third records may be hidden. Keep indices aligned.
    if not opts.hidden then
        us[82] = {player = opts.owner or 2, type = opts.kind or "horse", attack = opts.atk or 17,
                  hp = 300, category = opts.category or "soldier"}
    end
    local a = {}
    ai = {
        me = function() return 1 end,
        units = function() return {} end,
        tile = function() return {continent = 1} end,
        reach = function() return true end,
        time = function() return view.time end,
        take = function() end, move = function() end,
        unit = function(i) return us[i] end,
        keys = function(t)
            local out = {}
            for k in pairs(t) do out[#out + 1] = k end
            table.sort(out)
            return out
        end,
        class = function() return {attack = opts.ours or 21} end,
        memory = function(q)
            if q.buildings then return {} end
            assert(q.category == "soldier" and q.player == 2)
            return {{id = 81, type = "horse", hp = 10}, {id = 82, type = "horse", hp = 300},
                    {id = 83, type = "horse", hp = 10}}
        end,
        get = function(ids, fields)
            local cols = {}
            for _, k in ipairs(fields) do
                cols[k] = {}
                for i, id in ipairs(ids) do if us[id] then cols[k][i] = us[id][k] end end
            end
            return cols
        end,
        seen = function(q)
            assert(q.enemy and q.armed)
            return {82}
        end,
    }
    local pool = G.create(a, {role = "pool", task = "defend"})
    for i = 1, 24 do pool.units[i] = i end
    local g
    if opts.fight then
        g = G.create(a, {role = "push", task = "push", target = 2, x = 80, y = 40})
        g.cx, g.cy, g.strength, g.push_sent = 72, 40, opts.strength or 4000, view.time - 5000
    end
    push(view, {army = a, t = {deathmatch = opts.dm}})
    if opts.fight then return g.losing end
    return G.role(a, "push")
end

-- The 12,000 home force can cover 2 * (300 * 17 + 20 * 21).
-- Taking our own 21 for the visible unit instead vetoes the order.
local g = assert(run({}), "visible attack should permit a launch")
assert(#g.units == 20 and g.push_str == 10000)
assert(run({atk = 0}))
assert(run({floor = 6000}))
for _, opts in ipairs({{hidden = true}, {owner = 3}, {kind = "other"}, {floor = 6001},
                       {dm = true}, {era = ERA.stone}, {ours = 17, atk = 21}}) do
    assert(not run(opts))
end
-- One sample above 150% starts a losing streak. A tower is divided by four.
assert(run({fight = true}) == 0)
assert(run({fight = true, atk = 21, ours = 17}) == 1)
assert(run({fight = true, atk = 20}) == 0)
assert(run({fight = true, dm = true}) == 1)
assert(run({fight = true, era = ERA.stone}) == 1)
assert(run({fight = true, category = "building", strength = 900}) == 0)
assert(run({fight = true, category = "building", strength = 800}) == 1)
print("Visible and remembered weapon checks passed")
