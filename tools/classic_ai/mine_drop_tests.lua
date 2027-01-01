-- A five-miner patch can use a clear two-tile footprint even
-- when the settlement search needs more margin than the map allows.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local C = require("classic_lua.tune").C
local R = require("classic_lua.resource")
local B = require("classic_lua.build")
local E = require("classic_lua.econ")
local place = require("lib.place")
local view = {time=40000, era=ERA.stone, town_x=10, town_y=20}
local memory = {spears={}, t={personality={demand_split=true}}, bm={stalls={}}}
local mine = {id=31, type="ore", kind="iron", x=20, y=20}
local crew, served, spent, budget = 5, false, false, 100
local risk, closed, trapped, hostile = {}, {}, {}, {}
local tiles, probes = {}, 0

local function key(x, y) return x * 100 + y end
local function allow(x, y)
    for i=x,x+1 do
        for j=y,y+1 do tiles[key(i,j)] = true end
    end
end
ai = {
    keys=function(t)
        local keys = {}
        for k in pairs(t) do keys[#keys+1] = k end
        table.sort(keys)
        return keys
    end,
    used=function() return budget, 1000 end,
    can_place=function(_, x, y)
        assert(x >= 0 and y >= 0)
        probes = probes + 1
        return tiles[key(x, y)]
    end,
    reach=function(tx, ty, x, y)
        assert(tx == view.town_x and ty == view.town_y)
        return not closed[key(x, y)]
    end,
}
R.begin_step(view)
function R.class_of(class) return {size=class == mine.type and 1 or 2} end
function R.gatherers(id) assert(id == mine.id) return crew end
function R.drop_near(x, y, range)
    assert(x == mine.x and y == mine.y and range == 3)
    return served
end
function R.danger_at(_, x, y) return risk[key(x, y)] end
function R.enemy_near(x, y) return hostile[key(x, y)] end
function R.site_budget_spent() return spent end
function B.blocks_cutters(_, _, _, x, y) return trapped[key(x,y)] end
function place.spot() return nil end
local ordinary
function R.find_site(_, _, _, opts)
    assert(opts.margin)
    if ordinary then return 17, 18 end
end

local function expect(x, y, radius)
    probes = 0
    local a, b = E.drop_site(view, memory, C.settlement, mine, radius or 5)
    assert(a == x and b == y, string.format("expected %s,%s, got %s,%s", x,y,a,b))
    assert(probes < 90)
end

expect()
allow(22, 19)
ordinary = true
expect(17, 18)
ordinary = false
expect(22, 19)
mine.kind = "gold"
expect(22, 19)
mine.kind = "wood"
expect()
mine.kind = "iron"
tiles[key(23,20)] = nil
expect()
allow(22, 19)
crew = 4
expect()
crew, served = 5, true
expect()
served, spent = false, true
expect()
spent, budget = false, 760
expect()
budget = 100
view.era = ERA.prehistoric
expect()
view.era = ERA.stone
for _, mode in ipairs({"island", "planets", "deathmatch"}) do
    memory.t[mode] = true
    expect()
    memory.t[mode] = nil
end
for _, blocked in ipairs({risk, hostile, closed, trapped}) do
    blocked[key(22,19)] = true
    expect()
    blocked[key(22,19)] = nil
end
for _, blocked in ipairs({risk, hostile}) do
    blocked[key(20,20)] = true
    expect()
    blocked[key(20,20)] = nil
end

-- Among equally close sites prefer the shorter walk from home.
allow(16, 19)
expect(16, 19)
B.forbid_site(memory, C.settlement, 16, 19)
expect(22, 19)
memory.bm.stalls = {}
tiles = {}
allow(24, 19)
expect() -- Center is outside the drop radius.
tiles = {}
allow(23, 19)
expect(23, 19)
expect(nil, nil, 3)
allow(20, 18)
expect(20, 18)
print("Classic mine drop site checks passed")
