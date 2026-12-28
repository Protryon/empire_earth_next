-- Run with Lua from the repo root. Exercise the real site search
-- and food demand with fixed map, unit and price data.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local B = dofile((arg[1] or root) .. "/build.lua")
local C = T.C

local view = {time=60000, town_x=50, town_y=50, epoch=2, era=ERA.copper}
local memory = {t={epoch_count=ERA.space + 1, personality={claim_range=true}}}
local rm = R.state(memory)
local calls, answers
ai = {}
function ai.memory(q) assert(q.enemy and q.armed) return {} end
function ai.keys(t)
    local list = {}
    for k in pairs(t) do list[#list+1] = k end
    table.sort(list)
    return list
end
function ai.find_site(class, x, y, opts)
    assert(class == C.granary and x == 50 and y == 50)
    assert(opts.safe and opts.farms)
    local prev = calls[#calls]
    if opts.margin then
        assert(opts.min == (prev and prev.max + 1 or 4))
    else
        assert(opts.min == 4 and opts.max == prev.max and #calls == 2)
    end
    assert(opts.min <= opts.max and opts.max <= 30)
    assert(not memory.t.personality.claim_range or opts.max ^ 2 * 2 <= R.claim_range(memory) ^ 2)
    calls[#calls+1] = opts
    local answer = assert(answers[#calls], "unexpected search")
    return table.unpack(answer)
end

local P
local function choose(near, far, tight)
    R.begin_step(view)
    calls, answers = {}, {near, far, tight or {}}
    if P then view.field_wait, view.field_reason = P.can_wait_for_fields(view, memory) end
    local x, y, farm = B.find_site(view, memory, C.granary)
    assert(farm == nil, "plot count leaked into the farm foundation id")
    return x, y
end

local full, good = {55,50,8}, {55,50,7}
local coast, inland = {55,50,2}, {50,65,8}
assert(choose(full) == 55 and #calls == 1)
assert(choose(good) == 55 and #calls == 1)
assert(choose({55,50}, {}) == 55, "a two-value site result still works on older builds")
local x, y = choose(coast, inland)
assert(x == 50 and y == 65 and #calls == 2)
assert(choose({55,50,6}, {50,65,6}) == 55, "prefer home on ties")
assert(choose({}, {}) == nil)
assert(choose(coast, {}, {60,55,6}) == 60 and #calls == 3)
assert(choose(coast, {}) == nil, "let the claim expand before taking a poor site")

-- Run the economy manager's demand calculation with eight completed
-- fields. A full batch of new workers costs 750 food.
rm.claim_steps = 4
local share, reserve, farmers = 0, nil, {}
local wanted, farm = 100, C.farm
local U = dofile(root .. "units.lua")
package.loaded["classic_lua.units"] = U
package.loaded["classic_lua.build"] = B
package.loaded["classic_lua.econ"] = dofile(root .. "econ.lua")
P = require("classic_lua.purchasing")
memory.cp = {}
function U.workers() return 100 end
function P.wanted_citizens() return wanted end
function U.military() return 0 end
function U.cost(class)
    if class == C.barracks then return {food=100} end
    assert(class == C.citizen or class == "guard")
    return {food=class == C.citizen and 50 or 60}
end
function P.reserve_share() return share, reserve end
local finished = {}
function ai.units(q)
    assert(q.type == farm and q.built == true)
    return finished
end
function ai.gatherers() return farmers end
view.stock = {food=5000}
local report, original_print = {}, print
print = function(message) report[#report + 1] = message end
assert(choose(coast, {}) == 55, "a cramped island can still grow food at the claim limit")
assert(report[#report] == "classic_lua granary.site x=55 y=50 plots=2 empty=0")
for i = 1, 8 do finished[i] = i end
farmers[1] = 1
assert(choose(coast, {}) == 55, "working fields do not count as vacant")
assert(report[#report]:match(" empty=7$"))
farmers[1] = nil
share, reserve = 1000, {food=2640}
view.stock.food = 3389
assert(choose(coast, {}) == 55, "protect the advance and food for replacement workers")
assert(report[#report]:match("plots=2 food=3389 need=3390 orders=0 batch=750 advance=2640$"))
view.stock.food = 3390
memory.cp.favorite_land, memory.t.personality.standing_army_k = "guard", 150
assert(choose(coast, {}) == 55, "allow for a shortage of defenders")
memory.cp.favorite_land = nil
wanted = 135
local queue = B.state(memory).q[1]
queue[1] = {class=C.barracks}
assert(choose(coast, {}) == 55, "keep enough for the next workers and urgent construction")
assert(report[#report]:match("plots=2 food=3390 need=3490 orders=850 batch=750 advance=2640$"))
queue[1] = nil
assert(choose(full) == 55, "allow a full ring as usual")
assert(choose({55,50,4}, {}) == 55, "a half ring is enough")
assert(choose(coast, {}) == nil and #calls == 3, "wait if eight fields are already empty")
assert(report[#report] == "classic_lua granary.defer plots=2 food=3390 need=3390 orders=750 batch=750 advance=2640")
local reports = #report
view.time = view.time + 5000
assert(choose(coast, {}) == nil and #calls == 0, "do not scan again while waiting")
assert(#report == reports, "retry polling should not produce new orders")
print = original_print
farmers[1] = 1
assert(choose(coast, {}) == 55 and not memory.bm.granary_retry, "resume if farmers return")
farmers[1] = nil
assert(choose(coast, {}) == nil)
view.stock.food = 600
assert(choose(coast, {}) == 55, "resume if food runs low")
view.stock.food = 3390
assert(choose(coast, {}) == nil)
view.time = view.time + 60000
assert(choose(full) == 55 and #calls == 1, "check for cleared land after the wait")
share = 500
view.stock.food = 2070
assert(choose(coast, {}) == nil, "reserve only the pending share")
view.stock.food = 2069
assert(choose(coast, {}) == 55, "resume if the partial reserve is at risk")
farm = C.robotic_farm
memory.civ = {farm_type=farm}
view.stock.food = 2070
assert(choose(coast, {}) == 55, "an unstaffed robotic field is already productive")
memory.civ = nil
farm = C.farm
memory.bm = nil

rm.claim_steps = 0
rm.danger = {{x=55,y=50}}
assert(choose(full, inland) == 50)
rm.danger = nil
B.forbid_site(memory, C.granary, 54, 49)
assert(choose(full, inland) == 50)
assert(choose(full, {}) == nil)
memory.bm = nil
view.town_x = -1
assert(choose() == nil and #calls == 0)
rm.centres = {{x=50, y=50}}
assert(choose(full) == 55)
print("Classic Granary placement checks passed")
