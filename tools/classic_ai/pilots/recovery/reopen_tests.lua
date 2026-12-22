-- From the repository root, pass the pilot units.lua and its policy name.
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local U = dofile(assert(arg[1]))
local mode = arg[2]
assert(mode == "jobplan" or mode == "jobrefill" or mode == "jobreopen")

local C = T.C
local view = {epoch=3, time=200000, population_cap=540, population=80}
local memory = {t={personality={demand_split=true}}}
local rm, um = R.state(memory), U.state(memory)
um.enabled = true
local center = {id=42, built=true, producing=1074, queue=2, queued={1451}}
local target
ai = {
    unit=function(id) assert(id == center.id) return center end,
    units=function(q)
        if q.category == "building" or q.type == "center" then return {center.id} end
        return {}
    end,
}
function U.class_tech(_, class)
    if class == C.citizen then return {id=1074, producers={"center"}, epoch=0} end
    if class == C.female_citizen then return {id=1451, producers={"center"}, epoch=0} end
end
function U.ledger_cost() return {food=50} end
U.cost = U.ledger_cost
function U.can_afford() return false end
function U.workers() return 60 end
function U.wanted_citizens() return target end

local function update(want, expected)
    target = want
    view.time = view.time + 3000
    R.begin_step(view)
    U.update(view, memory)
    local pending = um.waiting[C.citizen] or 0
    assert(pending == expected, string.format("wanted %d unpaid, got %d", expected, pending))
    assert(rm.needs.food == 50 * pending)
    assert(#um.req[1] == (pending > 0 and 1 or 0))
    if pending > 0 then assert(um.req[1][1].n == pending) end
end

-- Reopen a few jobs during the original batch. Do not grow the
-- batch past eight or add the same request twice.
R.begin_step(view)
U.request(view, memory, C.citizen, 8)
update(67, 5)
view.population_cap = 82
update(69, 5)
view.population_cap = 540
update(69, mode == "jobplan" and 5 or 7)
update(69, mode == "jobplan" and 5 or 7)
update(95, mode == "jobplan" and 5 or 8)
update(64, 2)
update(58, 0)
assert(center.queue == 2 and center.queued[1] == 1451)

-- Only jobreopen restores requests when nothing unpaid remains.
update(72, mode == "jobreopen" and 8 or 0)
update(60, 0)
center.queue, center.producing, center.queued = 0, nil, {}
update(62, 2)
update(79, 2)
print("Classic reopened job checks passed for " .. mode)
