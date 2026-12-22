-- Exercise actual group assembly and the two different ways of ordering
-- temple units. Pass the directory produced by recovery/prepare.py.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")

local function find(fn, target, seen)
    if seen[fn] then return end
    seen[fn] = true
    for i = 1, math.huge do
        local name, child = debug.getupvalue(fn, i)
        if not name then return end
        if name == target then return child end
        if type(child) == "function" then
            local result = find(child, target, seen)
            if result then return result end
        end
    end
end
local function get(tag, name)
    local step = dofile(assert(arg[1]) .. "/" .. tag .. "/classic_lua/army.lua").step
    return assert(find(step, name, {}), "missing " .. name)
end

local function sorted(t)
    local keys = {}
    for key in pairs(t) do keys[#keys + 1] = key end
    table.sort(keys)
    return keys
end
ai = {
    me = function() return 1 end,
    time = function() return 3600000 end,
    take = function() end,
    move = function() return "ok" end,
    keys = sorted,
    units = function() return {} end,
    unit = function(id) return {id = id, player = 1, x = 10, y = 9, hp = 55, attack = 6} end,
    random = function(low) return low end,
    class = function(name)
        local temple = name == "priest" or name == "prophet"
        return {domain = "land", defense_unit = true, ai_kind = temple and 3 or 2}
    end,
}

local function setup(era)
    local b = {rps_selection_non_islands_k = 1000, specialized_unit_chance_k = 1000,
               priest_chance_k = 1000, priest_pop_percentage_k = 200, priest_max_per_group = 2,
               prophet_chance_k = 1000, prophet_pop_percentage_k = 200, prophet_max_per_group = 1}
    local view = {player = 1, time = ai.time(), era = era, town_x = 10, town_y = 9, population_cap = 300}
    return view, {cp = {era = era}, t = {personality = {}, behavior = b}, army = {}}
end

local function group(tag, era, names, held)
    local view, memory = setup(era)
    return get(tag, "create_group")(view, memory, 1, 1, 2, "defend", nil, nil,
        {count = #names, held = held or {}, slots = names, strength = 1000, sea_k = 0})
end

local function members(g)
    local out = {}
    for _, slot in ipairs(g.slots) do
        assert(not slot.asked)
        out[#out + 1] = slot.c
    end
    return table.concat(out, ",")
end
local function mixed() return {"prophet", "prophet", "priest", "inf02_spearman", "prophet"} end
local all = table.concat(mixed(), ",")
assert(members(group("rollcall", ERA.copper, mixed())) == all)
for _, tag in ipairs({"skipprophet", "logskipprophet", "skiptemple", "logskiptemple"}) do
    assert(members(group(tag, ERA.stone, mixed())) == all)
    local keep = tag:find("prophet", 1, true)
    local g = group(tag, ERA.copper, mixed())
    assert(members(g) == (keep and "priest,inf02_spearman" or "inf02_spearman"))
    assert(not group(tag, ERA.bronze, {"prophet"}))
    local existing = group(tag, ERA.middle, {"prophet"}, {{id = 101, type = "inf02_spearman"}})
    assert(#existing.units == 1 and existing.units[1] == 101 and #existing.slots == 0)
end

local function roll(tag, era, support)
    local _, mem = setup(era)
    local kinds = {[2] = {"inf02_spearman"}, [3] = {support}}
    local slots, left = get(tag, "counter_slots")(mem, kinds, {[2] = 1}, {}, 3, 2)
    assert(#slots == 3 and left == 0 and slots[1] == slots[2] and slots[1] == slots[3])
    return slots[1]
end
for _, name in ipairs({"priest", "prophet"}) do
    assert(roll("rollcall", ERA.copper, name) == name)
    for _, tag in ipairs({"truesupport", "fieldtroops"}) do
        assert(roll(tag, ERA.stone, name) == name)
        assert(roll(tag, ERA.copper, name) == "inf02_spearman")
        local v, m = setup(ERA.copper)
        local slots = get(tag, "special_slots")(v, m, 1, 30, 30, {}, {}, {}, {[3] = {name}})
        local want = tag == "truesupport" and name == "priest"
        assert(#slots == (want and 1 or 0))
    end
end
print("Classic temple recruitment checks passed")
