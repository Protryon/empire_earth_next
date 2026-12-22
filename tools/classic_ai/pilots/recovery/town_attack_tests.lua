-- Pass the directory produced by prepare.py to exercise both attack rules.
package.path = "data/ai/?.lua;" .. package.path
local G = require("lib.groups")
local ERA = require("lib.era")

local function attack(tag)
    local path = assert(arg[1]) .. "/" .. tag .. "/classic_lua/army.lua"
    local step = dofile(path).step
    for i = 1, math.huge do
        local name, fn = debug.getupvalue(step, i)
        assert(name, "missing push_step")
        if name == "push_step" then return fn end
    end
end

local function run(push, opts)
    local era = opts.era or ERA.bronze
    local e = {player = 2, town_x = 80, town_y = 40, epoch = opts.enemy or 1, seen_strength = opts.seen}
    local view = {time = 4200000, era = era, epoch = era, town_x = 30, town_y = 40, enemies = {e},
                  threat_strength = opts.threat or 0, citizens = 100}
    local towers, units = {}, {}
    for i = 1, opts.towers or 8 do
        towers[i] = {type = "tower", hp = (opts.first and i == 1) and opts.first or 100}
    end
    for id = 1, opts.count or 24 do
        units[id] = {id = id, player = 1, x = 28, y = 40, hp = id == 1 and opts.hp or 10, attack = 5,
                     type = id <= (opts.rams or 0) and "siege04_ram" or "inf02_spearman",
                     held = "lua", category = "soldier"}
    end
    ai = {
        me = function() return 1 end,
        units = function(query)
            if query.category == "soldier" and not query.held and opts.rams then return {1, 2} end
            return {}
        end,
        tile = function() return {continent = 1} end,
        unit = function(id) return units[id] end,
        reach = function() return opts.reach ~= false end,
        keys = function(t)
            local out = {}
            for k in pairs(t) do out[#out + 1] = k end
            table.sort(out)
            return out
        end,
        memory = function(opts)
            if opts.category == "soldier" then return {{type = "guard", hp = 100}} end
            assert(opts.buildings and opts.near[1] == 80 and opts.near[3] == 30)
            return towers
        end,
        class = function(name)
            return {attack = name == "guard" and 3 or 4, ai_kind = name == "siege04_ram" and 20 or 0}
        end,
        time = function() return view.time end,
        take = function() end,
        move = function() end,
        get = function(ids, fields)
            local cols = {}
            for _, k in ipairs(fields) do
                cols[k] = {}
                for i, id in ipairs(ids) do cols[k][i] = units[id][k] end
            end
            return cols
        end,
    }
    local a = {pushed = opts.pushed}
    local pool = G.create(a, {role = "pool", task = "defend"})
    for id = 1, #units do pool.units[id] = id end
    if opts.raid then G.create(a, {role = "raid", task = "raid"}) end
    push(view, {army = a})
    return G.role(a, "push"), #pool.units, a.push_hold
end

-- Twenty departing at fifty power each just meet the two-defense check.
-- Eight towers of a hundred each stop the ordinary attack.
local ordinary, two = attack("crosscrew"), attack("paircrew")
assert(not run(ordinary, {}))
local g, left, held = run(two, {})
assert(held and #g.units == 20 and left == 4)
assert(g.units[1] == 1 and g.units[20] == 20 and g.push_str == 1000 and g.cover_max == 0)
for _, case in ipairs({
    {count = 23}, {hp = 9}, {seen = 301}, {first = 101}, {enemy = 2},
    {threat = 1}, {raid = true}, {era = ERA.copper, enemy = 0}, {reach = false},
}) do
    local party, home, hold = run(two, case)
    assert(not party and home == (case.count or 24) and not hold)
end
-- The weaker rule can pick one tower. Neither fallback changes an
-- ordinary launch, including one with fewer than two epochs of lead.
assert(run(attack("edgecrew"), {first = 101}))
for _, step in ipairs({ordinary, two}) do
    assert(run(step, {enemy = 3, towers = 1}))
    local _, at_home, waiting = run(step, {towers = 1, raid = true})
    assert(at_home == 24 and waiting)
end
-- The observer must find rams among soldiers even if no unit has
-- a literal siege category. Only the first two IDs are in its query.
local output, check = print
print = function(s) if s:find("push.check ", 1, true) then check = s end end
local watched = run(attack("gunwatch"), {rams = 1})
print = output
assert(not watched and check and check:find("engines=1 held=1 free=0", 1, true))

-- Two engines can relax the epoch requirement. One can relax the
-- defense estimate in the other pilot, with both epochs still needed.
local lead, edge = attack("rolllead"), attack("rolledge")
assert(run(lead, {enemy = 2, rams = 2}))
assert(not run(lead, {enemy = 2, rams = 1}))
assert(not run(lead, {enemy = 3, rams = 2}))
assert(run(edge, {first = 101, rams = 1}))
assert(not run(edge, {first = 101, rams = 0}))
assert(not run(edge, {first = 101, rams = 1, enemy = 2}))

-- With a full force, every departing ID appears once, before the launch.
local rows = {}
print = function(s)
    if s:find("push.sent ", 1, true) or s:find("army.push sent=", 1, true) then
        rows[#rows + 1] = s
    end
end
local party = run(attack("rollcall"), {count = 60, towers = 1})
print = output
assert(#party.units == 48 and #rows == 4)
for chunk = 1, 3 do
    local start = (chunk - 1) * 20 + 1
    local items = table.concat(party.units, ",", start, math.min(start + 19, 48))
    assert(rows[chunk] == string.format("classic_lua push.sent id=%d n=48 phase=%d members=%s",
        party.id, ERA.bronze, items))
end
assert(rows[4]:find("army.push sent=48 ", 1, true))

local first = attack("breakin")
assert(run(first, {pushed = {[3] = true}}))
assert(not run(first, {pushed = {[2] = true}}))
assert(run(first, {pushed = {[2] = true}, towers = 1}))
local full, late = attack("crowdcrew"), attack("darksent")
assert(run(full, {count = 60, towers = 16}))
assert(not run(full, {count = 58, towers = 16}))
assert(not run(late, {count = 60, towers = 16}))
assert(not run(late, {count = 58, towers = 16, era = ERA.dark}))
assert(not run(late, {count = 60, towers = 16, era = ERA.dark, enemy = ERA.bronze}))
assert(not run(late, {count = 60, towers = 16, era = ERA.dark, threat = 1}))
assert(not run(late, {count = 60, towers = 16, era = ERA.dark, raid = true}))
local deployed, reserve = run(late, {count = 60, towers = 16, era = ERA.dark, enemy = ERA.copper})
assert(deployed and #deployed.units == 48 and reserve == 12)
assert(run(late, {towers = 1}))
print("Classic town attack checks passed")
