-- Run from the repository root. Exercise the shared mineral radius,
-- scout, storage decision and timber budget against one small map.
package.path = "data/ai/?.lua;" .. package.path
local T = require("classic_lua.tune")
local C, ERA = T.C, require("lib.era")
local R = require("classic_lua.resource")
local B = require("classic_lua.build")
local D = require("classic_lua.dispatch")
local X = require("classic_lua.explore")
local U = require("classic_lua.units")
local P = require("classic_lua.purchasing")

local function helper(parent, name)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(parent, i)
        assert(key, name)
        if key == name then return value end
    end
end

local survey = helper(X.step, "survey")
local next_plot = helper(P.prepare_age, "next_plot")
local close_metal = helper(helper(P.food_and_mines, "settlement_for"), "close_metal")
local view = {time=0, town_x=20, town_y=20, era=ERA.stone, epoch=1,
    stock={food=0, wood=125, stone=0, gold=0, iron=0}}
local memory = {spears={}, cp={era=ERA.stone}, ex={}, civ={farm_type=C.farm}, town_x=20, town_y=20,
    t={epoch_count=15, personality={demand_split=true}, behavior={mining_limit=6}, cheats={}},
    dispatch={time=0, logs={}}}
local rm = R.state(memory)
local function step()
    view.time = view.time + 15000
    memory.cp.era, memory.dispatch.time = view.era, view.time
    R.begin_step(view)
end
local units, guards, records = {}, {}, {}
ai = {get=dofile("tools/classic_ai/unit_columns.lua")}
function ai.unit(id) return records[id] end
function ai.units(q)
    if q.category == "soldier" then return guards end
    local ids = {}
    for _, id in ipairs(units[q.type] or {}) do
        if q.built == nil or records[id].built == q.built then
            ids[#ids + 1] = id
            if #ids == q.limit then break end
        end
    end
    return ids
end
local danger, reachable, x = {}, true, 51
function R.enemy_near(a) return danger[a] end
function ai.reach() return reachable end
local moves = 0
function ai.unexplored(tx, ty, opts)
    assert(tx == 20 and ty == 20 and opts.grid == 4 and #opts.skip <= 8)
    if moves == 1 then assert(opts.skip[1][1] == 51 and opts.skip[1][2] == 20) end
    return x, 20
end
function ai.move(ids, a, b)
    assert(ids[1] == 4 and a == x and b == 20)
    moves = moves + 1
    return "ok"
end
local dog = {id=4, type="domestic_wolf", x=20, y=20}
step()
assert(survey(view, memory, dog))
x = 61
assert(not survey(view, memory, dog))
x, reachable = 60, false
assert(not survey(view, memory, dog))
reachable, danger[60] = true, true
assert(not survey(view, memory, dog))
danger[60] = nil
for i = 1, 10 do
    x = 61 - i
    assert(survey(view, memory, dog))
end
assert(moves == 11 and #memory.ex.survey_skip == 8)
view.era, view.epoch = ERA.copper, 2
assert(not survey(view, memory, dog))

-- A first metal supply can still be opened. Once a crew is assigned
-- the next distant job needs real cover. Recheck after units move.
local iron = {id=37, kind="iron", x=61, y=20}
step()
assert(D.mine_ready(memory, iron))
rm.lists.iron = {1,2,3,4,5,6}
step()
assert(not D.mine_ready(memory, iron))
assert(D.mine_ready(memory, {id=38, kind="gold", x=61, y=20}))
assert(D.mine_ready(memory, {id=39, kind="iron", x=60, y=20}))
local tower = T.tower_class(view.era)
units[tower] = {45}
records[45] = {id=45, built=true, attack=25, range=500, x=56, y=20}
step()
assert(D.mine_ready(memory, iron))
records[45].range = 499
guards = {61,62}
for _, id in ipairs(guards) do
    records[id] = {x=61, y=30, hp=50, hp_max=100, attack=10, action="idle"}
end
records[62].inside = 50
step()
assert(not D.mine_ready(memory, iron))
records[62].inside = nil
step()
assert(D.mine_ready(memory, iron))
for _, action in ipairs({"attack", "move"}) do
    records[62].action = action
    step()
    assert(not D.mine_ready(memory, iron))
end
records[62].action = "patrol"
step()
assert(D.mine_ready(memory, iron))
records[62].hp = 49
step()
assert(not D.mine_ready(memory, iron))
local stone = {id=40, kind="stone", x=61, y=20}
rm.lists.stone = {7,8,9,10,11,12}
assert(D.mine_ready(memory, stone))
view.era = ERA.dark
step()
assert(not D.mine_ready(memory, iron))
assert(not D.mine_ready(memory, stone))
rm.lists.stone = {}
step()
assert(D.mine_ready(memory, stone))
view.era = ERA.copper

-- An outlying iron crew can earn adjacent storage before the ordinary
-- claim grows to its radius. A threatened or unworked mine cannot.
local miners = 5
function R.gatherers(id) return id == iron.id and miners or 0 end
step()
assert(not close_metal(view, memory, C.settlement, iron, false, "iron"))
iron.x = 60
assert(close_metal(view, memory, C.settlement, iron, false, "iron"))
danger[60] = true
assert(not close_metal(view, memory, C.settlement, iron, false, "iron"))
danger[60], miners = nil, 4
assert(not close_metal(view, memory, C.settlement, iron, false, "iron"))

-- Only a full gold crew within the mining radius can tighten spacing.
-- Keep the wider buffer on partially staffed gold, even inside the claim.
local gold = {id=iron.id, kind="gold", x=26, y=20}
local drops = R.drops
function R.drops() return {} end
local function close_gold()
    return close_metal(view, memory, C.settlement, gold, false, "gold")
end
assert(not close_gold())
miners, gold.x = 5, 60
assert(close_gold())
assert(not close_metal(view, memory, C.settlement, gold, false, "iron"))
gold.x = 61
assert(not close_gold())
gold.x, danger[60] = 60, true
assert(not close_gold())
danger[60] = nil
function R.drops() return {{x=64, y=20, size=3}} end
assert(not close_gold())
R.drops, miners = drops, 4

function U.cost(class) return {wood=class == C.granary and 125 or 50} end
U.ledger_cost = U.cost
function U.class_tech() return {producible=true, epoch=2} end
local function plan()
    step()
    view.field_class, view.field_wood = next_plot(view, memory, memory.civ)
    return view.field_class
end
assert(plan() == C.granary and view.field_wood == 125)
local ok, why = P.can_afford(view, memory, {wood=10}, 1, C.archery_range)
assert(not ok and why == "field")
assert(P.can_afford(view, memory, {wood=125}, 1, nil, true))
for _ = 1, 5 do assert(plan() == C.granary) end
assert(not plan(), "a blocked reservation expires")
assert(#memory.bm.q[3] == 1 and rm.needs.wood == 125, "charge the queue only once")
memory.bm.q[3] = {}
P.remove_costs(memory, U.cost(C.granary), 1)
units[C.farm] = {100,101}
records[100] = {id=100, built=false, hp=1, x=22, y=20}
records[101] = {id=101, built=false, hp=1, x=25, y=20}
danger[22] = true
assert(plan() == C.farm and view.field_wood == 50)
local _, _, target = B.find_site(view, memory, C.farm)
assert(target == 101, "skip the dangerous foundation")
for id = 100, 131 do
    records[id] = {id=id, built=true, x=25, y=20}
    units[C.farm][id-99] = id
end
assert(not plan(), "four full rings release the wood")
units[C.farm] = {}
memory.civ.farm_type = C.robotic_farm
assert(not plan())
memory.civ.farm_type, memory.t.island = C.farm, true
assert(not plan())
print("Classic opening survey, mining cover and field budget checks passed")
