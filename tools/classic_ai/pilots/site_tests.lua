-- Load the prepared builder, including its real queue, timers and cost accounting.
local C = {settlement="b_settlement", house="b_house",
           dock="b_dock", navy_yard="b_navy_yard", space_dock="b_space_dock"}
local reason, workers, events, attempts
local function cost(class) return class end
local function book(m, class, n) m.needed[class] = (m.needed[class] or 0) + n end
local modules = {
    ["classic_lua.tune"] = {C=C},
    ["classic_lua.units"] = {
        class_tech=function() return {epoch=0, producible=true} end,
        can_afford=function() return true end,
        has_unfinished=function() return false end,
        cost=cost, ledger_cost=cost,
    },
    ["classic_lua.resource"] = {
        add_costs=book, remove_costs=function(m, class, n) book(m, class, -n) end,
        touch=function() end,
    },
}
local env = {
    require=function(name) return assert(modules[name]) end,
    print=function(s) events[#events+1] = s end,
    ai={
        keys=function() return {} end,
        units=function() return {} end,
        build=function(ids, class, x, y)
            attempts[#attempts+1] = {ids[1], class, x, y}
            if class == C.settlement and reason then return "refused", reason end
            return "ok"
        end,
    },
}
local build = assert(loadfile(assert(arg[1]) .. "/classic_lua/build.lua", "t",
                              setmetatable(env, {__index=_G})))()
build.available_citizens = function() return workers end
build.find_builder = function() return workers[1] end
build.find_site = function() return 4, 9 end

local function step(failure, x, y, next_request)
    reason, workers, events, attempts = failure, {{id=1}, {id=2}}, {}, {}
    local v, m = {time=1, epoch=0}, {t={personality={}}, needed={}}
    build.queue(v, m, C.settlement, false, false, x, y)
    if next_request then build.queue(v, m, C.house, false, false, 2, 3) end
    build.update(v, m)
    return m
end

local m = step("cannot_place", 42, 63, true)
assert(not build.is_queued(m, C.settlement) and m.needed[C.settlement] == 0)
assert(#attempts == 2 and attempts[2][2] == C.house and m.needed[C.house] == 0)
assert(events[3] == "classic_lua build.blocked b_settlement x=42 y=63")
assert(events[4] == "classic_lua build.start b_house" and #events == 4)
assert(step("cannot_place", 0, 63).needed[C.settlement] == 0)
for _, case in ipairs({{"cannot_place"}, {"busy", 42, 63}}) do
    m = step(table.unpack(case))
    assert(build.is_queued(m, C.settlement) and m.needed[C.settlement] == 1)
    assert(#attempts == 1 and #events == 1)
end
m = step(nil, 42, 63, true)
assert(m.needed[C.settlement] == 0 and m.needed[C.house] == 1 and #attempts == 1)
assert(events[3] == "classic_lua build.start b_settlement")
print("settlement queue checks passed")
