-- Exercise the queued and unqueued phases of the spareplots pilot.
local root = "data/ai/classic_lua/"
local src = assert(arg[1]) .. "/"
local function module(path, name)
    local m = dofile(path .. name .. ".lua")
    package.loaded["classic_lua." .. name] = m
    return m
end
local T = module(root, "tune")
local R = module(root, "resource")
module(root, "units")
local B = module(src, "build")
local E = module(src, "econ")
local function helper(parent, name)
    for i=1,math.huge do
        local key, fn = debug.getupvalue(parent, i)
        assert(key, name)
        if key == name then return fn end
    end
end
local split = helper(helper(E.update, "update_wanted"), "split_by_demand")
local check = helper(split, "blocked_ring")
local build = helper(B.update, "start_building")
local view, memory, fields, grant, requests, opened
local function setup()
    view = {time=605000, epoch=3, town_x=40, town_y=20, stock={food=1100, wood=1000}}
    memory = {t={personality={demand_split=true, surplus=1000}}, bm={}}
    fields, grant, requests, opened = {71,72,73,74}, true, {}, nil
    R.begin_step(view)
    R.state(memory)
end
ai = {
    units=function(q)
        assert(q.type == T.C.farm and not q.built and q.limit == 12)
        return fields
    end,
}
function R.farms(_, built, n)
    assert(n == 1)
    return opened == built and {75} or {}
end
function R.unit(id) return id == 71 and {built=false} or nil end
function B.queue(_, _, class, append, front)
    assert(class == T.C.granary and append and not front)
    if not grant then return nil end
    local request = {class=class, x=0, y=0}
    requests[#requests+1] = request
    return request
end
function B.available_citizens() return {1} end
local function expect(n)
    check(view, memory, memory.rm, T.C.farm)
    assert(#requests == n)
end

setup()
view.stock.wood = 999
expect(0)
for _, flag in ipairs({"deathmatch", "island", "planets"}) do
    setup()
    memory.t[flag] = true
    expect(0)
end
setup()
fields = {71,72,73}
expect(0)
for id=74,82 do fields[#fields+1] = id end
expect(0)
setup()
opened = false
expect(0)
opened, grant = nil, false
expect(0)
assert(memory.rm.granary_more_t == nil)
grant = true
expect(1)
assert(requests[1].relief_field == 71 and memory.rm.granary_more_t == view.time)
expect(1)
-- A safe unfinished plot or a free finished field retires the request.
-- The test supplies no placement API. Any new site search would fail.
for _, finished in ipairs({false,true}) do
    opened = finished
    assert(build(view, memory, requests[1], 3))
end
opened = nil
requests[1].relief_field = 99
assert(build(view, memory, requests[1], 3))
print("Classic blocked plot checks passed")
