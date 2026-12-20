-- Run with Lua from the repo root. Only engine queries are stubbed.
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local B = dofile((arg[1] or root) .. "/build.lua")
local C = T.C

local view = {time=60000, town_x=50, town_y=50, epoch=2}
local memory = {t={personality={claim_range=true}}}
local rm = R.state(memory)
local calls, answers
ai = {}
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

local function choose(near, far, tight)
    R.begin_step(view)
    calls, answers = {}, {near, far, tight or {}}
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
rm.claim_steps = 4
assert(choose(coast, {}) == 55, "a cramped island can still grow food at the claim limit")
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
