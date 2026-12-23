-- Run against the scripts prepared by prepare.py.
package.path = "data/ai/?.lua;" .. package.path
local root = assert(arg[1])
local R = require("classic_lua.resource")
local C = require("classic_lua.tune").C
local ERA = require("lib.era")

local function get_relief(f)
    for i = 1, math.huge do
        local name, fn = debug.getupvalue(f, i)
        assert(name, "missing relief")
        if name == "relief" then return fn end
    end
end

local state, attempts
local function begin(tag)
    local U = dofile(root .. "/" .. tag .. "/classic_lua/units.lua")
    local run = get_relief(U.update)
    local v = {era = ERA.copper, epoch = 2, army_count = 2, army_strength = 1000, threat_strength = 1500,
        stock = {food = 3000, wood = 0, stone = 0, gold = 200, iron = 500},
        income = {gold = 60}, income_total = {food = 5500, gold = 300, iron = 500}}
    local um = {req = {{{class = "horse", n = 40}}, {}, {}, {}}, waiting = {horse = 40}}
    local m = {civ = {advancing = true}, um = um}
    state, attempts = {v = v, m = m, workers = 40, queued = 0, queue = 0, result = "ok"}, 0
    ai = {
        techs = function(q)
            assert(q.id == 37)
            return {{producible = true, affordable = not state.unavailable}}
        end,
        train = function(id, class, amount)
            assert(id == 3 and class == "horse" and amount == 1)
            attempts = attempts + 1
            return state.result
        end,
    }
    R.touch = function(id) assert(id == 3) end
    R.class_of = function() return {category = state.category or "soldier"} end
    U.cost = function(k) return k == C.citizen and {food = 50} or {food = 40, gold = 60} end
    U.class_tech = function() return {id = 37} end
    U.hire_for_jobs = function() return not state.exempt end
    U.workers = function() return state.workers end
    U.military_in_production_now = function() return state.queued end
    U.reserve_share = function() return state.share or 1000, {food = 1800, gold = 900, iron = 500} end
    U.is_military_class = function(class) return class == "horse" end
    U.can_afford = function() return state.ordinary end
    U.producers = function() return {{queue = 2, id = 1}, {queue = state.queue, id = 3}} end
    return function(expected)
        local before = um.waiting.horse
        run(v, m, um)
        assert(um.waiting.horse == before - expected and um.req[1][1].n == before - expected, tag)
    end
end

for _, deny in ipairs({
    function(s) s.exempt = true end,
    function(s) s.m.civ.advancing = false end,
    function(s) s.v.era = ERA.stone end,
    function(s) s.v.threat_strength = 1000 end,
    function(s) s.v.army_count = 12 end,
    function(s) s.queued = 10 end,
    function(s) s.workers = 11 end,
    function(s) s.share = 999 end,
    function(s) s.category = "ship" end,
    function(s) s.queue = 1 end,
    function(s) s.unavailable = true end,
    function(s) s.ordinary = true end,
    function(s) s.v.stock.gold = 59 end,
    function(s) s.v.stock.food = 89 end,
    function(s) s.v.stock.gold = 840 end, -- one income interval from the goal
    function(s) s.v.income.gold = 59 end,
}) do
    local run = begin("payready")
    deny(state)
    run(0)
    assert(attempts == 0)
end

local run = begin("payready")
state.result = "failed"
run(0)
assert(attempts == 1 and not state.m.um.relief)
state.result = "ok"
run(1)
run(1)
assert(state.m.um.relief.n == 2)
state.v.stock.food = 1800
run(0)
state.v.income.food = 40
run(1)
for tag, limit in pairs({paypair = 2, paywave = 8, paywatch = 0}) do
    run = begin(tag)
    state.v.income.gold = tag == "paypair" and 60 or 0
    for _ = 1, limit do run(1) end
    run(0)
    state.v.epoch, state.v.era = 3, ERA.bronze
    run(limit == 0 and 0 or 1)
end
run = begin("payburst")
state.v.income.gold = 0
for _ = 1, 10 do run(1) end

run = begin("paywage")
for _ = 1, 4 do run(1) end
run(0)
state.v.income_total.gold = 480
run(1)
run(0)
for _, tag in ipairs({"paypurse", "payflow"}) do
    run = begin(tag)
    run(1)
    run(0)
    state.v.income_total.gold = 540
    run(tag == "payflow" and 1 or 0)
    state.v.epoch, state.v.era = 3, ERA.bronze
    run(1)
end
if arg[2] == "later" then
    for _, tag in ipairs({"lastpay", "lastpush"}) do
        run = begin(tag)
        run(0)  -- the test starts in Copper
        state.v.epoch, state.v.era = 3, ERA.bronze
        state.v.stock.iron = 100
        state.v.income.iron = 5
        state.result = "failed"
        run(0)
        assert(attempts == 1 and not state.m.um.relief)
        state.result = "ok"
        for _ = 1, 8 do run(1) end
        run(0)
    end
    run = begin("lastpay")
    state.v.epoch, state.v.era = 3, ERA.bronze
    run(0)  -- gold is needed last
    state.v.stock.iron = 100
    run(0)  -- no current iron income
    state.v.income.iron = 30
    run(0)  -- buying would leave less than two intervals to catch up
    state.v.income.iron = 25
    run(1)
end
print("Defense funding limits, threats, worker jobs, prices, queues and failed orders passed")
