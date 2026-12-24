-- Load the patched units.lua and exercise its actual queue scan and substitute decision.
package.path = "data/ai/?.lua;" .. package.path
local U = dofile(assert(arg[1]))
local R = require("classic_lua.resource")
local T = require("classic_lua.tune")
local function up(fn, name, replacement)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        assert(key, name)
        if key == name then
            if replacement then debug.setupvalue(fn, i, replacement) end
            return value
        end
    end
end
local start = up(U.update, "substitute")
local hired
up(start, "start_production", function(_, _, request, n, extra)
    assert(n == 1 and extra and not hired)
    hired = request.class
    return 1
end)
local producing, queued = {1,2}, {{1,1,1},{}}
local ready, hold, count = false, false, 40
local view = {era=3, epoch=3, army_count=1, threat_strength=100, army_strength=40,
              costs={{type="bow",military=true},{type="foot",military=true},{type="horse",military=true}},
              stock={food=130,wood=0,stone=0,gold=0,iron=30}}
local req = {req={{},{},{{class="bow",n=4}},{}}, waiting={bow=4}}
local costs = {bow={gold=30,wood=40}, foot={food=30,iron=30}, horse={food=80,iron=40}}
ai = {
    units=function() return {30,31} end,
    get=function() return {producing=producing,queued=queued} end,
    techs=function(f) return {{producible=true, affordable=(f.id ~= 1 or ready)}} end,
}
package.loaded["classic_lua.army"] = {favorite_land_ok=function() return true end}
U.tree = function() return {byId={{makes="bow"},{makes="ship"}}} end
U.hire_for_jobs = function() return true end
U.is_military_class = function() return true end
U.workers = function() return count end
U.class_tech = function(_, name) return {id=({bow=1, foot=3, horse=4})[name]} end
U.cost = function(name) if name==T.C.citizen then return {food=50} end return costs[name] end
U.can_afford = function(_,_,_,_,_,_,estimate) assert(estimate) return not hold end
U.producers = function(_,name) return {{queue=(name=="bow" and not ready) and 4 or 0}} end
R.class_of = function(name) return {category="soldier", domain=name=="ship" and "sea" or "land"} end
local function check(expected)
    hired = nil
    start(view, {}, req)
    assert(hired == expected, "expected "..tostring(expected).." got "..tostring(hired))
end
local n, land, active = U.military_in_production_now(view, true)
assert(n==5 and land==4 and active==1)
assert(U.military_in_production_now(view)==5)
check("foot")
view.stock.food = 129
check()
view.stock.food = 130
costs.bow.iron = 1
check()
view.stock.iron = 31
check("foot")
ready = true
check()
ready, hold = false, true
check()
hold, count = false, 11
check()
count, producing = 40, {2,2}
check()
producing = {1,1}
check()
producing, view.era = {1,2}, 2
check()
view.era, view.army_count = 3, 4
check()
view.army_count, view.threat_strength = 3, 40
check()
view.threat_strength, req.req[3] = 41, {}
check()
print("second producer checks passed")
