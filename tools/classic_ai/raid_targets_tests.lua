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
package.loaded["classic_lua.army"] = A
local S = require("classic_lua.strategy")
local raid = S.raid
local refresh = binding(A.prepare, "refresh_members")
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
        local cols = {id = {}, player = {}, inside = {}, type = {}}
        for k, id in ipairs(ids) do
            cols.type[k] = id == 7 and "gun_siege04_catapult" or "inf02_spearman"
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

-- Releasing a target applies to troops already in the field and to
-- the next party, including a fallback chosen inside the controller.
do
    local D = require("classic_lua.dispatch")
    local function paused(...)
        local m = ready(26)
        m.dispatch = {time=view.time, paused={...}}
        return m
    end
    local town = {x=65, y=64, until_ms=view.time+180000}
    local mine = {x=23, y=9, until_ms=view.time+180000}
    local m = paused(town, mine)
    raid(view, m)
    assert(not G.role(m.army, "raid"), "no reachable target outside the pause")
    view.enemies[2] = {player=3, town_x=76, town_y=81}
    m = paused(town, mine)
    raid(view, m)
    assert(G.role(m.army, "raid").target == 3, "look beyond the nearest enemy")
    view.enemies[2] = nil

    ai.tile = function() return {} end
    local function advance(m, task)
        local allowed = D.objective_filter(m)
        local a = m.army
        local party = G.role(a, "raid")
        if not party then
            party = G.create(a, {task=task, role=task, target=2})
            party.units = {31}
        end
        party.state, party.route, party.same_land = "moving", false, true
        G.role(a,"pool").manual = true
        G.step(view, a, nil, true, nil, allowed)
        return party
    end
    m = paused(town)
    raid(view, m)
    assert(G.role(m.army, "raid"), "the mine is a valid alternative to a paused town")
    assert(advance(m, "raid").x == 20)
    assert(advance(paused(mine), "raid").x == 65, "skip the former mine")
    assert(advance(paused(mine, town), "raid").state == "arrived")
    assert(advance(paused(town), "attack").state == "arrived")
    m = paused(mine)
    m.dispatch.time = mine.until_ms
    assert(not D.objective_filter(m) and advance(m, "raid").x == 20)

    -- Two neighboring mine circles overlap on the group's position.
    -- Both destinations count as reached, even if the previous order
    -- was for just one. Retain a third valid route if there is one.
    local function overlap(third)
        local m = paused(town)
        local a = m.army
        a.gspots[2] = {{x=2, y=7, t=view.time}, {x=11, y=7, t=view.time}}
        if third then a.gspots[2][3] = {x=25, y=8, t=view.time-1} end
        local g = G.create(a, {task="raid", role="raid", target=2, x=2, y=7})
        g.units = {35}
        return advance(m, "raid")
    end
    assert(overlap(true).x == 25, "skip both reached sites before choosing the next one")
    assert(overlap(false).state == "arrived", "no target remains outside the arrival circle")

    -- A blocked tile between the soldiers is not their shoreline.
    -- The center still governs arrival, but cannot start a route.
    do
        local unit, reach, route = ai.unit, ai.reach, ai.route
        local function across(split, blocked, role)
            local m = paused(town)
            local a = m.army
            G.role(a, "pool").manual = true
            local g = G.create(a, {task="raid", role=role or "raid", target=2})
            g.units, g.same_land, g.route, g.state = {101,102,103}, true, true, "moving"
            local pos, start = {[101]=2, [102]=4, [103]=15}
            ai.unit = function(id)
                local u = unit(id)
                u.x = pos[id] or u.x
                return u
            end
            ai.reach = function(x, _, goal)
                return x ~= 7 and goal ~= 30 and not (split and x == 15 and goal == 20)
            end
            ai.route = function(x, y, tx, ty)
                start = {x,y,tx,ty}
                return {{tx,ty}}
            end
            G.step(view, a, nil, true, nil, function(x)
                return x ~= 65 and not (blocked and x == 20)
            end)
            return g, start
        end
        local party, leg = across()
        assert(party.cx == 7 and party.cy == 7 and party.x == 20)
        assert(table.concat(leg, ",") == "4,7,20,9", "route from the nearest soldier")
        assert(across(true).state == "arrived", "one member cannot walk there")
        assert(across(false, true).state == "arrived", "respect the paused objective and known tower")
        assert(across(false, false, "searaid").state == "arrived", "keep the landing controller's checks")
        ai.unit, ai.reach, ai.route = unit, reach, route
    end

    local previous = ai.memory
    ai.memory = function()
        return {{id=71, type="hut", x=20, y=9}, {id=90, type="hut", x=32, y=13}}
    end
    assert(advance(paused(mine), "push").x == 32)
    ai.memory, ai.tile = previous, nil
end

-- The small Stone opening still goes directly to the reachable site.
view.era, view.epoch = ERA.stone, 1
memory, pool = ready(10)
notes = {}
raid(view, memory)
g = G.role(memory.army, "raid")
assert(g.same_land and g.x == 20 and #g.units == 7 and #pool.units == 3)
assert(notes[#notes - 1] == "classic_lua party.sent id=" .. g.id .. " n=7 phase=1 members=" ..
    table.concat(g.units, ","), "log only the seven Stone raiders, excluding the home guard")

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
assert(notes[#notes]:find("army.raid sent=14", 1, true) and notes[#notes]:find("guns=1", 1, true))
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
