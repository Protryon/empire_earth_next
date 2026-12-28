-- Exercise the real town and guard-post scores with controlled army reports.
package.path = "data/ai/?.lua;" .. package.path
local Army = dofile((arg[1] or "data/ai/classic_lua") .. "/army.lua")
local ERA = require("lib.era")
local R = require("classic_lua.resource")

local function find(fn, name)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        assert(key, name)
        if key == name then return value end
    end
end
local threat = find(find(Army.support_towns, "send_aid"), "town_threat")
local mem = {cp = {era = ERA.bronze}, t = {difficulty = 1, personality = {demand_split = true}}}
local town = {l = 32, r = 48, t = 37, b = 53}
local enemy = {cx = 48, cy = 47, strength = 900}
local guard = {cx = 48, cy = 47, strength = 225}
local reports = {army_enemies = {{player = 2, armies = {enemy}}}, army_own_armies = {}, army_strength = 3000}
R.memo = function(key) return assert(reports[key], key) end

local function measure()
    local score, player, points = threat(mem, town, true)
    local plain, target, empty = threat(mem, town, false)
    assert(player == 2 and target == player and score == plain and #empty == 0)
    assert(#points <= 1)
    local p = points[1]
    if p then assert(p.x == 48 and p.y == 47) end
    return score, p and p.enemy or 0, p and p.own or 0, #points
end

-- A crossing at the edge keeps the full inside score. All three
-- difficulty radii fall off continuously in squared distance.
for difficulty, radius in ipairs({15, 30, 55}) do
    mem.t.difficulty = difficulty - 1
    local last, post = measure()
    assert(last == 600 and post == 1350)
    for i = 1, radius do
        enemy.cx = 48 + i
        local score, pressure, _, n = measure()
        assert(score <= last and pressure <= post)
        if i < radius then
            assert(pressure > 0 and n == 1)
        else
            assert(score == 0 and pressure == 0 and n == 0)
        end
        last, post = score, pressure
    end
    enemy.cx = 48
end

mem.t.difficulty = 1
enemy.cx = 48 + 18
local total, posted = measure()
assert(total == 384 and posted == 864)
reports.army_own_armies[1] = guard
-- Those already in town are credited once across the whole town.
local inside, _, cover = measure()
assert(inside == 309 and cover == 0)
for i = 1, 15 do
    guard.cx = 48 + i
    local score, _, held = measure()
    assert(held == 225 - i * i and score == (1152 - held) * 1000 // 3000)
end

-- Keep the port's original distance calculation outside the land trial.
guard.cx = 48 + 9
local function original()
    local score, pressure, held = measure()
    assert(score == (900 + 324 - 81) * 1000 // 3000 and pressure == 324 and held == 81)
end
mem.cp.era = ERA.copper
original()
mem.cp.era = ERA.industrial
for _, mode in ipairs({"deathmatch", "island", "planets"}) do
    mem.t[mode] = true
    original()
    mem.t[mode] = nil
end
mem.t.personality.demand_split = false
original()
mem.t.personality.demand_split = true
assert(measure() == (1152 - 144) * 1000 // 3000)
print("Town pressure and cover tests passed")
