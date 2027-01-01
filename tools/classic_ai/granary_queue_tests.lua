-- Run from the repository root. An optional path selects another build.lua.
-- Exercise the real build queue, Granary search and per-step site limit.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local U, C = {}, T.C
package.loaded["classic_lua.units"] = U
local B = dofile(arg[1] or (root .. "build.lua"))
package.loaded["classic_lua.build"] = B
local P = require("classic_lua.purchasing")
local view, memory, earlier, order, sites, started, room, affordable
ai = {keys=function() return {} end, units=function() return {} end}
function ai.memory(q) assert(q.enemy and q.armed) return {} end

function U.hire_for_jobs(m) return not m.t.deathmatch end
function U.class_tech(_, kind)
    local epoch = (kind == C.granary or kind == C.stable or kind == C.university) and 2
        or kind == C.archery_range and 1 or kind == C.space_dock and 14 or kind == C.siege_factory and 3 or 0
    return {producible=true, epoch=epoch}
end
function U.cost() return {wood=100} end
U.ledger_cost = U.cost
function P.can_afford(_, _, _, _, kind) return kind ~= C.granary or affordable end
function U.has_unfinished() return false end
function B.available_citizens_now() return {{id=23}} end
function B.find_builder() return B.available_citizens()[1] end
function ai.find_site(kind, x, y, opts)
    sites[#sites+1] = kind
    assert(#sites <= 16)
    if kind == C.granary then
        assert(opts.farms and opts.safe)
        if room == "partial" and opts.max == 13 then return 61, 26, 4 end
        if room == "full" and opts.margin then return 55, 28, 8 end
        if not opts.margin and room then return 61, 26, 4 end
    elseif kind == C.siege_factory and room then
        assert(opts.safe and opts.margin)
        return 58, 24
    elseif kind == C.space_dock then
        return 30, 10
    end
end
function ai.build(ids, kind, x, y)
    assert(ids[1] == 23 and not started)
    if kind == C.granary then
        if room == "full" then assert(x == 55 and y == 28)
        else assert(x == 61 and y == 26) end
    end
    started = kind
    return "ok"
end

local search = B.find_site
function B.find_site(v, m, kind)
    order[#order+1] = kind
    if kind ~= C.barracks then return search(v, m, kind) end
    -- Represent an earlier request searching several centers without a match.
    for i = 1, earlier do R.find_site(kind, 0, 0, {}) end
end
local function start(n, second)
    view = {time=4987331, town_x=52, town_y=24, epoch=3, era=ERA.bronze}
    memory = {t={epoch_count=ERA.space + 1, behavior={drop_off_distance=9}, personality={claim_range=true}}}
    earlier, room, affordable = n, true, true
    P.request_building(view, memory, C.barracks)
    P.request_building(view, memory, second or C.granary)
end
local function step()
    R.begin_step(view)
    order, sites, started = {}, {}, nil
    P.construct(view, memory)
    view.time = view.time + 3078
    return R.state(memory).needs.wood
end

-- The university is allowed to spend the wood held for the granary.
-- Restart that reservation only after the build command succeeds.
do
    local function university(era, plot, queued, refused)
        start(0, C.university)
        local campus = memory.bm.q[3][1]
        campus.x, campus.y = 55, 28
        affordable = false
        view.era, view.epoch = era, era
        view.stock = {food=30, wood=70}
        memory.civ = {plot=plot, plot_count=7, plot_until=view.time-1}
        local prior, built = memory.civ.plot_until, ai.build
        if refused then ai.build = function() return "refused", "cannot_place" end end
        if queued then P.request_building(view, memory, C.granary) end
        local now = view.time
        step()
        ai.build = built
        assert((started == C.university) == (not refused))
        assert(B.is_queued(memory, C.granary) == queued)
        if era == ERA.copper and plot == C.granary and queued and not refused then
            assert(memory.civ.plot_until == now + 90000)
            assert(R.state(memory).needs.wood == 200, "do not reserve another granary")
        else
            assert(memory.civ.plot_until == prior)
        end
    end
    university(ERA.copper, C.granary, true)
    university(ERA.copper, C.granary, true, true)
    university(ERA.copper, C.granary, false)
    university(ERA.copper, C.farm, true)
    university(ERA.bronze, C.granary, true)
end

for _, slots in ipairs({14, 16, 17}) do
    start(slots)
    assert(step() == 200 and #sites == 16 and R.site_budget_spent())
    assert(not started and memory.rm.claim_steps == 0)
    assert(step() == 100 and started == C.granary, "interrupted Granary never gets its last search")
    assert(#sites == 3 and #memory.bm.q[3] == 0 and #memory.bm.q[1] == 1)
    assert(step() == 100 and order[1] == C.barracks)
end

-- A retry still prefers a newly available full ring.
start(16)
step()
room = "full"
assert(step() == 100 and started == C.granary and #sites == 1)

-- A long search on a busy turn can exhaust the instruction share
-- before the site's call limit. A four-plot candidate must wait for
-- the comparison with the rest of the town.
start(1)
room = "partial"
function ai.used() return #sites >= 2 and 1400001 or 1400000, 2000000 end
assert(step() == 200 and #sites == 2 and R.site_budget_spent())
assert(not started and memory.rm.claim_steps == 0 and memory.bm.granary_first)
assert(not R.find_site(C.barracks, 0, 0, {}) and #sites == 2)
room = "full"
assert(step() == 100 and started == C.granary and #sites == 1)

-- The same share limit applies when only the tight footprint is left.
start(0)
assert(step() == 200 and #sites == 2 and R.site_budget_spent() and not started)
function ai.used() return 0, 2000000 end
assert(step() == 100 and #sites == 3 and started == C.granary)
ai.used = nil

-- A request with enough searches starts in normal order on the same step.
start(13)
assert(step() == 100 and #sites == 16 and not R.site_budget_spent())
assert(order[1] == C.barracks and started == C.granary)

-- A complete search that fails to find a site should expand the claim
-- and return to normal priority. Each request runs at most once per step.
start(14)
step()
room, earlier = false, 0
assert(step() == 200 and not started)
assert(#order == 2 and order[1] == C.granary and order[2] == C.barracks)
assert(memory.rm.claim_steps == 1)
room = true
assert(step() == 100 and order[1] == C.barracks and started == C.granary)

-- Priority never waives cost or forces a removed queue entry to reappear.
start(16)
step()
affordable = false
assert(step() == 200 and #order == 1 and order[1] == C.barracks)
start(16)
step()
memory.bm.q[3] = {}
step()
assert(#order == 1 and order[1] == C.barracks)

-- One failed retry still leaves three of the four normal attempts.
start(16)
step()
room, earlier = false, 0
for i = 1, 4 do P.request_building(view, memory, C.barracks, true) end
assert(step() == 600 and #order == 4 and order[1] == C.granary)
assert(#memory.bm.q[1] == 5 and #memory.bm.q[3] == 1)

-- The space opening still has the first turn, then the pending Granary.
start(16)
step()
view.epoch, view.era, memory.t.space, memory.t.deathmatch = 14, ERA.space, true, true
P.request_building(view, memory, C.space_dock)
assert(step() == 200 and started == C.space_dock)
assert(step() == 100 and started == C.granary)
-- Both searches were interrupted. Food still goes first. On the next
-- pass the first siege site can finally be tried on a fresh budget.
start(16)
P.request_building(view, memory, C.siege_factory)
assert(step() == 300 and not started and memory.bm.granary_first and memory.bm.factory_first)
assert(step() == 200 and started == C.granary and memory.bm.factory_first)
assert(step() == 100 and started == C.siege_factory and #sites == 1 and not memory.bm.factory_first)
assert(#memory.bm.q[4] == 0 and #memory.bm.q[1] == 1)

-- If the request went away, the priority turn vanishes with it.
start(16)
P.request_building(view, memory, C.siege_factory)
step()
memory.bm.q[4] = {}
step()
step()
assert(not started and not memory.bm.factory_first and order[1] == C.barracks)

-- A Bronze town on 3085 repeatedly spent its four tries on the same
-- blocked requests. A factory with a site must still get its turn.
start(0, C.archery_range)
P.request_building(view, memory, C.stable)
P.request_building(view, memory, C.university)
P.request_building(view, memory, C.siege_factory)
assert(step() == 500 and #order == 4 and not started)
assert(order[1] == C.barracks and order[2] == C.archery_range
    and order[3] == C.stable and order[4] == C.university)
assert(step() == 400 and #order == 1 and started == C.siege_factory)
assert(step() == 400 and order[1] == C.barracks and not started)

-- Four failures in one age. Wrap through the affordable ages first,
-- leaving the space request alone and charging only actual starts.
start(0)
for i = 1, 3 do P.request_building(view, memory, C.barracks, true) end
P.request_building(view, memory, C.space_dock)
assert(step() == 600 and #order == 4)
affordable = false
assert(step() == 600 and #order == 4 and not started)
assert(#memory.bm.q[15] == 1 and #memory.bm.q[3] == 1)
affordable = true
assert(step() == 600 and #order == 4)
assert(step() == 500 and started == C.granary)

-- A blocked granary's retry retains priority and counts as one of four.
start(16)
step()
room, earlier = false, 0
for i = 1, 3 do P.request_building(view, memory, C.barracks, true) end
P.request_building(view, memory, C.siege_factory)
assert(step() == 600 and #order == 4 and order[1] == C.granary)
assert(not started and #memory.bm.q[3] == 1)
room = true
assert(step() == 500 and started == C.granary and #order == 1)
-- A settlement waited for savings at (59,86) on 49236. The site
-- was legal when queued. The same order failed with 118 builders.
do
    local build, output = ai.build, print
    local refusal, calls, drops
    ai.build = function(ids, kind, x, y)
        if kind == C.settlement or kind == C.house or refusal == "search" then
            if refusal ~= "search" then assert(x == 59 and y == 86) end
            calls = calls + 1
            return "refused", refusal == "search" and "cannot_place" or refusal, 0
        end
        return build(ids, kind, x, y)
    end
    print = function(line)
        if line:find("^classic_lua build%.drop ") then drops[#drops+1] = line end
    end
    for _, kind in ipairs({C.settlement, C.house}) do
        start(0)
        refusal, calls, drops = "cannot_place", 0, {}
        P.request_building(view, memory, kind, true, false, 59, 86)
        assert(step() == 100 and calls == 1 and not B.is_queued(memory, kind))
        assert(#drops == 1 and drops[1] == "classic_lua build.drop " .. kind .. " reason=cannot_place at=59,86")
        assert(started == C.granary, "a rejected plot should not block the next request")
        assert(step() == 100 and calls == 1 and not started)
    end
    -- Keep the same plot through a temporary shortage. Conversely a
    -- request without coordinates can pick another plot on its next turn.
    start(0)
    refusal, calls, drops = "cannot_afford", 0, {}
    P.request_building(view, memory, C.settlement, true, false, 59, 86)
    assert(step() == 200 and calls == 1 and B.is_queued(memory, C.settlement) and #drops == 0)
    refusal = "cannot_place"
    assert(step() == 100 and calls == 2 and #drops == 1)
    start(0)
    refusal, calls, drops = "search", 0, {}
    assert(step() == 200 and calls == 1 and #drops == 0 and B.is_queued(memory, C.granary))
    ai.build, print = build, output
    assert(step() == 100 and started == C.granary)
end

-- A consumed request does not imply that a foundation was placed.
-- On 48605 a blocked granary was repeatedly dropped with no builder.
do
    local find, output = B.find_builder, print
    local records = {}
    print = function(line)
        if line:find("^classic_lua build%.") and not line:find("build.queue", 1, true) then
            records[#records+1] = line
        end
    end
    B.find_builder = function() end
    start(0)
    assert(step() == 100 and not started and not B.is_queued(memory, C.granary))
    assert(#records == 1 and records[1] == "classic_lua build.drop b_granary reason=no_builder")
    B.find_builder = find
    start(0)
    assert(step() == 100 and started == C.granary)
    assert(#records == 2 and records[2] == "classic_lua build.start b_granary")

    local plot
    B.find_site = function(v, m, class)
        if class == C.farm and plot then return 61, 28, plot end
    end
    B.builder_clear = function() return true end
    ai.unit = function(id) return id == plot and {id=plot, type=C.farm, built=false} end
    ai.repair = function(ids, fid)
        assert(ids[1] == 23 and fid == plot)
        return "ok", "none", 1
    end
    start(0, C.farm)
    assert(step() == 100 and not started)
    assert(#records == 3 and records[3] == "classic_lua build.drop b_farm reason=no_plot")
    plot = 115
    start(0, C.farm)
    assert(step() == 100 and not started)
    assert(#records == 4 and records[4] == "classic_lua build.resume b_farm")
    print = output
end
-- Only one local builder can be added between normal passes. Test the
-- live citizen price, a changed plot price, and route and budget guards.
do
    local calls, sent, risk, budget, walk, other, clear
    local function reset()
        calls, sent, risk, budget, walk, clear = 0, {}, false, 0, 8, true
        view = {time=1000, era=ERA.space, epoch=14, stock={food=599,wood=65}}
        memory = {t={epoch_count=15}, civ={farm_type=C.robotic_farm}}
        other = {action="build", target=31}
    end
    function U.cost(kind) return kind == C.citizen and {food=40} or {wood=65} end
    function ai.used() return budget, 1000 end
    function ai.units(q)
        if q.category == "citizen" then return {30} end
        if q.type == C.robotic_farm and q.built == false then
            calls = calls + 1
            return {31,32,33}
        end
        return {}
    end
    function ai.unit(id)
        if id == 30 then return other end
        return {id=id,type=C.robotic_farm,x=21,y=23,hp=1}
    end
    function ai.get() return {stalled={},target={}} end
    function R.enemy_near() return risk end
    function B.find_builder() return {id=24,x=21+walk,y=23} end
    function B.builder_clear() return clear end
    function P.send_crew(v, m, ids, command, target)
        assert(v == view and m == memory and #ids == 1 and ids[1] == 24 and command == ai.repair)
        sent[#sent+1] = target
        return "ok"
    end
    local function run(ms)
        view.time = ms
        R.begin_step(view)
        P.construct(view, memory)
    end
    reset()
    run(1000)
    run(30999)
    assert(#sent == 0 and calls == 0)
    run(34000)
    assert(#sent == 1 and sent[1] == 32 and calls == 1)
    run(37500)
    assert(#sent == 1 and calls == 1)
    run(64000)
    assert(#sent == 2 and calls == 2)

    for _, change in ipairs({
        function() view.stock.wood = 64 end,
        function() view.stock.food = 600 end,
        function() memory.t.deathmatch = true end,
        function() memory.civ.farm_type = C.farm end,
        function() budget = 801 end,
    }) do
        reset()
        run(1000)
        change()
        run(31000)
        assert(#sent == 0 and calls == 0)
    end
    for _, change in ipairs({
        function() risk = true end,
        function() clear = false end,
        function() walk = 9 end,
    }) do
        reset()
        run(1000)
        change()
        run(31000)
        assert(#sent == 0 and calls == 1)
    end
end
print("Classic Granary and siege factory queue checks passed")
