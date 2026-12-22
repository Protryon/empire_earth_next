-- Run with the directory created by prepare.py.
local root = assert(arg[1])
package.path = "data/ai/?.lua;" .. package.path
local R = require("classic_lua.resource")
local C = require("classic_lua.tune").C
local ERA = require("lib.era")
local view, memory, lists, buildings, cost, share, trained, denied
local function start_of(update)
    for i = 1, math.huge do
        local key, fn = debug.getupvalue(update, i)
        assert(key, "missing start_production")
        if key == "start_production" then return fn end
    end
end

local U, start
local function load_rule(name)
    U = dofile(root .. "/" .. name .. "/classic_lua/units.lua")
    start = start_of(U.update)
    U.cost = function() return cost end
    U.producers = function() return buildings end
    U.reserve_share = function()
        return share, {food = 2640, gold = 1320, iron = 1320}
    end
end

local function reset()
    view = {era = ERA.copper, stock = {food = 4200, gold = 1309, iron = 606}}
    memory = {t = {personality = {claim_needed = true}, epoch_count = 3}, civ = {advancing = true}}
    lists = {gold = {10}, iron = {}}
    cost = {food = 200, gold = 200}
    share, denied = 1000, false
end
R.state = function() return {lists = lists} end
R.touch = function(id) assert(trained[#trained] == id) end
R.class_of = function(class)
    return {category = class == "galley" and "ship" or "soldier"}
end
ai = {
    train = function(id, _, n)
        assert(n == 1)
        if denied then return "refused" end
        trained[#trained + 1] = id
        return "ok"
    end
}

local function expect(class, queues, count, expected)
    buildings, trained = {}, {}
    for i, n in ipairs(queues) do buildings[i] = {id = i, queue = n} end
    local waiting = U.state(memory).waiting
    waiting[class] = count
    local made = start(view, memory, {class = class}, count)
    assert(table.concat(trained, ",") == expected, class .. " got " .. table.concat(trained, ","))
    assert(made == #trained and waiting[class] == count - made)
end

for _, policy in ipairs({"templewatch", "nowwatch", "standwatch", "rearwatch"}) do
    load_rule(policy)
    reset()
    expect("prophet", {2, 0}, 4, "2,1,2,1")
end

for _, policy in ipairs({"templeslots", "nowbatch", "standby", "rearline", "templeone"}) do
    load_rule(policy)
    reset()
    local one = policy == "templeone"
    local two = policy == "standby"
    expect("prophet", {0, 0}, 6, one and "1" or two and "1,2,1,2" or "1,2")
    expect("priest", {1, 0}, 4, one and "" or two and "2,1,2" or "2")
    expect("emissary", {2}, 4, "")
    expect("prophet", {}, 3, "")
    expect("citizen", {2}, 3, "1,1,1")
    expect(C.female_citizen, {2}, 3, "1,1,1")
    local land = policy == "nowbatch" or two
    expect("horseman", {2}, 2, land and "" or "1,1")
    expect("galley", {2}, 2, (land or policy == "rearline") and "" or "1,1")
    denied = true
    expect("prophet", {0}, 3, "")

    reset()
    view.stock.gold = 1720
    expect("prophet", {2}, 5, "1,1")
    cost = {food = 0, gold = 0, wood = 10}
    expect("prophet", {2}, 3, "1,1,1")
    reset()
    share = 999
    expect("prophet", {2}, 3, "1,1,1")
    reset()
    lists.iron = {7}
    expect("prophet", {2}, 3, "1,1,1")
    lists.gold = {}
    expect("prophet", {2}, 3, "")
    reset()
    view.stock.iron = 1320
    expect("prophet", {2}, 3, "1,1,1")
    reset()
    memory.civ.advancing = false
    expect("prophet", {2}, 3, "1,1,1")
    reset()
    memory.t.personality.claim_needed = false
    expect("prophet", {2}, 3, "1,1,1")
    for _, mode in ipairs({"island", "planets", "deathmatch"}) do
        reset()
        memory.t[mode] = true
        expect("prophet", {2}, 3, "1,1,1")
    end
    for _, era in ipairs({ERA.stone, ERA.bronze}) do
        reset()
        view.era = era
        expect("prophet", {2}, 3, "1,1,1")
    end
end

print("Classic Bronze queue checks passed")
