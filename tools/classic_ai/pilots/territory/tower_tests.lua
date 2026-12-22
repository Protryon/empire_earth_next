-- With no arguments, exercise the current queue and placement together.
-- For archived pilots, pass the policy, build.lua and optionally econ.lua.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local root = "data/ai/classic_lua/"
local policy = arg[1] or "crew_guard"
local economy = arg[3] or (not arg[1] and root .. "econ.lua")
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local B = dofile(arg[2] or root .. "build.lua")
local function helper(fn, name)
    local seen = {}
    local function search(f)
        if seen[f] then return end
        seen[f] = true
        for k = 1, math.huge do
            local key, value = debug.getupvalue(f, k)
            if not key then break end
            if key == name then return value end
            if type(value) == "function" then
                local nested = search(value)
                if nested then return nested end
            end
        end
    end
    return assert(search(fn),name)
end
local view = {epoch=2, era=ERA.copper, time=42, town_x=10, town_y=20}
local memory = {t={epoch_count=ERA.space + 1, personality={},behavior={tower_spacing_k=1200}},rm={centres={{active=true,u={2}}}}}
local class = T.tower_class(2)
local mine = {id=2,type="ore",kind="gold",amount=100,x=22,y=20}
local tower = {id=1,type=class,attack=5,built=true,x=18,y=20,range=400}
local records = {tower,mine}
local crew,allowed,danger,connected,claimed = 6,true,false,true,true
ai = {}
function ai.class()
    if not arg[1] then return {size=1,base_range=400,range=500} end
    return {size=1,range=400}
end
function ai.unit(id) return records[id] end
function ai.units() return {1} end
function ai.gatherers() return {[2]=crew} end
function ai.reach() return connected end
function ai.route(x,y,tx,ty)
    if connected then return {{tx,ty}} end
end
function ai.can_place() return allowed end
function ai.find_site(c,x,y,opts)
    assert(c==class and opts.margin)
    if policy == "crew_guard" then assert(opts.max == 0) end
    if allowed then return x,y end
end
function R.enemy_near() return danger end
function R.in_claim() return claimed end
local function site(f)
    view.time=view.time+1000
    R.begin_step(view)
    return f(view,memory,class,mine.id)
end
local fn
if policy == "crew_guard" then
    fn = helper(B.update,"crew_tower_site")
    mine.x=31
    memory.rm.danger={{x=31,y=20}}
    assert(not site(fn))
    memory.rm.danger=nil
    local x,y=site(fn)
    assert(x == 28 and y == 20)
    if not arg[1] then
        -- Five tiles fits the original four-tile spacing but would
        -- fail a six-tile test calculated from the live range.
        tower.x, tower.range = 23, 500
        x,y=site(fn)
        assert(x == 28 and y == 20, "crew guard keeps the covered approach")
        local reach, range = helper(B.find_site, "tower_reach2")(class)
        assert(reach == 36 and range == 4, "coast, gate and choke use class reach")
        tower.x, tower.range = 18, 400
    end
    assert(not fn(view,memory,class,1234))
    claimed = false
    assert(not site(fn))
    claimed = true
    tower.x = mine.x
    assert(not site(fn))
    tower.x = 18
else
    fn = helper(B.find_site,"close_gap")
    local x,y=site(fn)
    assert(x and R.d2(x,y,10,20)<=16 and R.d2(x,y,18,20)>=16)
    -- A single tower cannot cover two gaps this far apart.
    mine.x=33
    assert(not site(fn))
    mine.x=22
end
crew=0
assert(not site(fn))
crew,danger=6,true
assert(not site(fn))
danger,allowed=false,false
assert(not site(fn))
allowed,connected=true,false
assert(not site(fn))
connected,memory.t.deathmatch=true,true
assert(not site(fn))
memory.t.deathmatch,view.epoch, view.era=false,1, ERA.stone
assert(not site(fn))
if policy == "crew_guard" and economy then
    package.loaded["classic_lua.build"] = B
    local U = {}
    package.loaded["classic_lua.units"] = U
    function U.class_tech() return {epoch = 2, producible = true} end
    function U.has_unfinished() return false end
    function U.ledger_cost() return {stone = 75} end
    local E = dofile(economy)
    local request = helper(E.update, "guard_sites")
    local start = helper(B.update, "start_building")
    local function order(epoch, deathmatch)
        memory.bm, memory.rm.guard_last = nil, nil
        memory.rm.needs = {stone = 0}
        view.epoch, view.era, memory.t.deathmatch = epoch, epoch, deathmatch
        R.begin_step(view)
        request(view, memory)
        local q = B.state(memory).q[3]
        assert(#q == 1 and memory.rm.needs.stone == 75)
        assert(not B.queue(view, memory, q[1].class, false, true))
        assert(#q == 1 and memory.rm.needs.stone == 75)
        return q[1]
    end
    assert(not order(1, false).guard)
    assert(not order(2, true).guard)
    local req = order(2, false)
    assert(req.guard == mine.id and req.class == class)
    local worker = {id = 99, x = 14, y = 20}
    function B.available_citizens_now() return {worker} end
    function B.find_builder() return worker end
    function B.find_site() return 40, 40 end
    function ai.keys() return {} end
    local placed
    function ai.build(ids, kind, x, y)
        assert(ids[1] == worker.id and kind == class)
        placed = {x, y}
        return "ok"
    end
    assert(start(view, memory, req))
    assert(R.d2(placed[1], placed[2], mine.x, mine.y) <= 16)
    -- The crew can disperse while the queue waits for a builder.
    crew = 0
    R.begin_step(view)
    assert(start(view, memory, req))
    assert(placed[1] == 40 and placed[2] == 40)
    -- Requests read from an older save have no target field.
    crew, req.guard = 6, nil
    R.begin_step(view)
    assert(start(view, memory, req))
    assert(placed[1] == 40 and placed[2] == 40)
end
print("Classic tower tests passed for "..policy)
