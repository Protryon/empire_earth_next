-- From the repository root. Optional first argument is a Classic module directory.
-- Run the real demand calculation, building queue and budget against a small map.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local root = arg[1] or "data/ai/classic_lua"
local function load_classic(name)
    local module = dofile(root .. "/" .. name .. ".lua")
    package.loaded["classic_lua." .. name] = module
    return module
end
local T, R = load_classic("tune"), load_classic("resource")
local U, E, B = load_classic("units"), load_classic("econ"), load_classic("build")
package.loaded["classic_lua.ferry"] = {step=function() end, water_map=function() return false end}
local C = T.C
local P = require("classic_lua.purchasing")
local memory, view, rm, foundation, extra, enemy, vacancies, checks, sites, receipt, builder
ai = {keys=function() return {} end}
function ai.units(opts)
    if opts.type == C.granary then
        if extra then return {foundation.id, 12} end
        if not opts.built then return {foundation.id} end
    end
    return {}
end
function ai.memory() return enemy and {enemy} or {} end
function ai.unit(id) if id == foundation.id then return foundation end end
function U.class_tech(_, kind)
    if kind == C.granary then return {producible=true, epoch=2} end
end
function U.cost(class)
    if class == C.granary then return {wood=106} end
    assert(class == C.citizen)
    return {food=50}
end
U.ledger_cost = U.cost
function P.wanted_citizens() return 50 end
function U.workers() return 40 end
function P.reserve_share() return 0 end
function P.can_afford(_, _, _, _, kind) return kind == C.granary and view.stock.wood >= 106 end
function E.gather_capacity(_, _, kind) return kind == "food" and 6 or 0 end
function R.farms() return vacancies end
function B.available_citizens_now() return builder and {{id=13}} or {} end
function B.find_builder() return B.available_citizens()[1] end
function ai.find_site(class, x, y, opts)
    if class == C.barracks then return end
    assert(x == 40 and y == 40 and opts.safe and opts.farms and not opts.margin)
    assert(class == C.granary)
    checks = checks + 1
    assert(opts.min == (checks == 1 and 4 or 9))
    assert(opts.max == (checks == 1 and 8 or 13))
    return table.unpack(assert(sites[checks]))
end
function ai.build(ids, kind, x, y)
    assert(ids[1] == 13 and not receipt and kind == C.granary)
    receipt = {x=x, y=y}
    return "ok"
end
local function setup()
    view = {time=100000, town_x=40, town_y=40, epoch=2, era=ERA.copper, stock={food=0, wood=212, stone=0, gold=0, iron=0}}
    memory = {cp={}, t={epoch_count=ERA.space + 1, waterless=true, personality={claim_range=true, demand_split=true,
        floor_k={food=0, wood=0, stone=0, gold=0, iron=0}}}}
    rm = R.state(memory)
    rm.init, rm.next_assign, rm.next_check = true, 9999999, 9999999
    for i = 1, 16 do rm.lists.wood[i] = i end
    foundation = {id=11, type=C.granary, x=58, y=58, hp=1, built=false}
    enemy = {x=58, y=58}
    checks, sites, vacancies = 0, {{44,40,3}, {49,40,7}}, {}
    extra, receipt, builder = false, nil, true
end
local function inspect(ms)
    view.time = ms
    R.begin_step(view)
    view.needs, view.demand = {}, P.demand(view, memory)
    E.update(view, memory)
    P.food_and_mines(view, memory, view.needs)
    return B.state(memory).q[3][1]
end
local function request()
    assert(not inspect(100000))
    assert(not inspect(275000))
    assert(inspect(280000).backup_of == foundation.id)
    assert(#B.state(memory).q[3] == 1 and rm.needs.wood == 106)
end
local function done()
    P.construct(view, memory)
    assert(#B.state(memory).q[3] == 0 and rm.needs.wood == 0 and rm.claim_steps == 0)
    assert(not inspect(view.time+240000))
end

setup()
request()
done()
assert(receipt.x == 44 and checks == 1)
setup()
sites[1][3] = 2
request()
done()
assert(receipt.x == 49 and checks == 2)
setup()
request()
foundation.hp = 2
view.time = view.time + 1000
R.begin_step(view)
P.construct(view, memory)
assert(not receipt and checks == 0 and not B.is_queued(memory, C.granary))

-- A temporary lack of builders leaves one request pending.
setup()
request()
builder = false
P.construct(view, memory)
assert(not receipt and checks == 0 and B.is_queued(memory, C.granary))
builder = true
assert(inspect(300000) and #B.state(memory).q[3] == 1)
done()
assert(receipt.x == 44)

-- Losing the last site lookup this step must not count as a completed search.
setup()
request()
for i=1,16 do R.find_site(C.barracks, 0, 0, {}) end
P.construct(view, memory)
assert(not receipt and R.site_budget_spent() and B.is_queued(memory, C.granary))
assert(inspect(290000))
done()
assert(receipt.x == 44)

for _, block in ipairs({
    function() enemy = {x=40,y=40} end,
    function() rm.danger = {{x=44,y=40,t=view.time}} end,
    function() sites = {{44,40,2}, {49,40,2}} end,
    function() sites = {{44,40}, {}} end,
}) do
    setup()
    request()
    block()
    R.begin_step(view)
    done()
    assert(not receipt and checks == 2)
end

for _, prevent in ipairs({
    function() memory.t.deathmatch = true end,
    function() view.epoch, view.era = 1, ERA.stone end,
    function() rm.uses_fishing = true end,
    function() view.stock.food = 750 end,
    function() vacancies = {1} end,
    function() rm.lists.wood[16] = nil end,
    function() extra = true end,
    function() enemy = nil end,
    function() foundation.pending = true end,
    function() foundation.hp = 2 end,
    function() view.stock.wood = 211 end,
}) do
    setup()
    prevent()
    assert(not inspect(100000) and not inspect(300000))
end
setup()
enemy = nil
assert(not inspect(100000))
rm.danger = {{x=58,y=58,t=280000}}
assert(inspect(280000).backup_of == foundation.id)
setup()
assert(not inspect(100000))
foundation.id = 20
assert(not inspect(280000))
assert(inspect(460000).backup_of == 20)
print("Classic backup Granary checks passed")
