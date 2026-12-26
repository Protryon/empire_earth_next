-- Use an installed Classic or pass a pilot's army.lua.
package.path = "data/ai/?.lua;" .. package.path
local A = dofile(arg[1] or "data/ai/classic_lua/army.lua")
local G = require("lib.groups")
local ERA = require("lib.era")
local function binding(fn, key)
    for i = 1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, key)
        if name == key then return value end
    end
end
local raid = binding(A.step, "raid_step")
local refresh = binding(A.step, "refresh_members")
local view = {time = 3000000, epoch = 2, era = ERA.copper, town_x = 5, town_y = 5,
              enemies = {{player = 2, town_x = 65, town_y = 64}}, threat_strength = 0}
local promoted = false
ai = {
    me = function() return 1 end,
    keys = function(t)
        local out = {}
        for k in pairs(t) do out[#out + 1] = k end
        table.sort(out)
        return out
    end,
    memory = function(opts)
        return opts.near[1] == 40 and {{type = "tower"}} or {}
    end,
    seen = function() return {} end,
    class = function() return {attack = 10} end,
    unit = function(id) return {id = id, x = 6, y = 7, hp = 10, attack = 2, player = 1} end,
    reach = function(_, _, x) return x ~= 30 end,
    time = function() return view.time end,
    take = function() end,
    move = function() end,
    used = function() return 0, 1000 end,
    get = function(ids)
        local cols = {id = {}, player = {}, inside = {}}
        for k, id in ipairs(ids) do
            cols.id[k], cols.player[k] = promoted and id == 3 and 103 or id, 1
        end
        return cols
    end,
}

local function ready(n)
    local spots = {{x = 20, y = 9, t = 70}, {x = 30, y = 8, t = 90}, {x = 40, y = 7, t = 100}}
    local a = {spots_t = view.time, gspots = {[2] = spots}, hits = {}}
    local pool = G.create(a, {role = "pool", task = "defend"})
    for i = 1, n do pool.units[i] = i end
    pool.state = "arrived"
    return {army = a, me = 1, spears = true, t = {personality = {}}}, pool
end

-- Site 40 has a tower. The most recent unguarded site at 30
-- is offshore. The land party can visit 20 and then the town.
local say, notes = print, {}
print = function(line) notes[#notes + 1] = line end
local memory, pool = ready(26)
raid(view, memory)
local g = G.role(memory.army, "raid")
assert(g.same_land and #g.units == 24 and #pool.units == 2)
local from = {g.cx or 6, g.cy or 7}
assert(G.raid_place(view, memory.army, 2, -1, -1) == 30)
assert(G.raid_place(view, memory.army, 2, -1, -1, from) == 20)
assert(G.raid_place(view, memory.army, 2, 20, 9, from) == 65)
view.enemies[1].town_x = 30
assert(G.raid_place(view, memory.army, 2, 20, 9, from) == nil)
view.enemies[1].town_x = 65

-- Combat logs can link every member, even past a script trace line
-- and across an upgrade. Report actual members once in ID order here.
local launches, next_id = 0, 1
for _, line in ipairs(notes) do
    if line:find("party.sent ", 1, true) then
        assert(line:find("id=2 n=24 phase=2", 1, true))
        for id in line:match("members=([%d,]+)"):gmatch("%d+") do
            assert(tonumber(id) == next_id)
            next_id = next_id + 1
        end
        launches = launches + 1
    end
end
assert(launches == 2 and next_id == 25)
promoted = true
refresh(view, memory, memory.army)
assert(g.units[3] == 103)
assert(notes[#notes]:find("party.swap id=2 old=3 new=103", 1, true))

-- The small Stone opening still goes directly to the reachable site.
view.era, view.epoch = ERA.stone, 1
memory, pool = ready(10)
raid(view, memory)
g = G.role(memory.army, "raid")
assert(g.same_land and g.x == 20 and #g.units == 7 and #pool.units == 3)

-- A dead or converted soldier can still be listed in the pool.
-- Neither it nor a garrison can count toward the departure or reserve.
local live = ai.get
ai.get = function(ids)
    local c = live(ids)
    c.id[1], c.player[2], c.inside[4] = nil, 2, 800
    c.id[5] = c.id[3]  -- two old handles for one upgraded fighter
    return c
end
memory, pool = ready(13)
raid(view, memory)
assert(not G.role(memory.army, "raid"), "only nine active soldiers")
view.era, view.epoch = ERA.bronze, 3
memory, pool = ready(19)
raid(view, memory)
assert(not G.role(memory.army, "raid"), "only fifteen active soldiers")
memory, pool = ready(20)
notes = {}
raid(view, memory)
g = assert(G.role(memory.army, "raid"))
assert(g.raid_n == 14 and #g.units == 14 and g.units[1] == 103 and g.units[14] == 18)
assert(#pool.units == 3 and pool.units[1] == 4 and pool.units[2] == 19 and pool.units[3] == 20)
assert(notes[#notes]:find("army.raid sent=14", 1, true))
ai.get = live

-- Defense takes priority even when a fully staffed party is ready.
view.era, view.epoch = ERA.bronze, 3
view.threat_strength, view.army_strength = 250, 250
memory, pool = ready(30)
raid(view, memory)
assert(G.role(memory.army, "raid") == nil and #pool.units == 30)
if arg[2] == "guard" or arg[2] == "quarter" then
    local quarter = arg[2] == "quarter"
    view.threat_strength = 0
    local function departure(n, d, age, sent, deathmatch)
        local m, home = ready(n)
        m.t.deathmatch = deathmatch
        m.army.hits[601] = {x=view.town_x + d, y=view.town_y, t=view.time - age}
        m.army.hits[602] = {x=view.town_x, y=view.town_y, t=view.time - 60000}
        raid(view, m)
        local party = G.role(m.army, "raid")
        assert(party and #party.units == sent and #home.units == n - sent)
    end
    departure(16, 24, 59999, quarter and 11 or 7)
    departure(17, 12, 0, quarter and 12 or 7)
    departure(22, 10, 9234, quarter and 15 or 10)
    departure(44, 1, 1000, quarter and 30 or 20)
    departure(16, 25, 0, 14)
    departure(16, 24, 60000, 14)
    departure(16, 8, 1, 14, true)
    view.era, view.epoch = ERA.stone, 1
    departure(10, 5, 10, 7)
end
print = say
print("Classic land raid and roster checks passed")
