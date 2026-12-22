-- Pass the prepared econ.lua and the name of the transfer policy.
local function load_module(name)
    local value = dofile("data/ai/classic_lua/" .. name .. ".lua")
    package.loaded["classic_lua." .. name] = value
    return value
end
load_module("tune")
local R = load_module("resource")
load_module("units")
local E = dofile(assert(arg[1]))
local policy = assert(arg[2])
local function helper(parent, name)
    for i=1,math.huge do
        local key, fn = debug.getupvalue(parent, i)
        assert(key, name)
        if key == name then return fn end
    end
end
local assign = helper(E.update, "assign_gatherers")
local view, memory, rm, worker, count, stopped, sent, enemy, alternate
local mine = {id=246, kind="iron", x=33, y=65}
local tree = {id=325, kind="wood", x=43, y=79}
local raider = {x=43, y=74, range=500}
ai = {
    unit=function(id) return ({[246]=mine, [325]=tree, [500]=raider})[id] end,
    gatherers=function() return {[246]=count} end,
    stop=function(ids) assert(ids[1] == 2) stopped = true end,
    seen=function(q)
        assert(q.enemy and q.armed and q.limit == 16 and q.near[3] == 16)
        if enemy then return {500} end
        return {}
    end,
    explore=function() error("worker should not be exploring") end,
}
local function setup()
    view = {time=50000, epoch=2, stock={wood=1000}}
    memory = {t={personality={demand_split=true, moves_per_cycle=1}, behavior={mining_limit=6}}}
    R.begin_step(view)
    rm = R.state(memory)
    rm.wanted.wood = 1
    rm.lists.iron = {1,2}
    worker = {id=2, x=34, y=65, action="gather", target=246}
    count, stopped, sent, alternate, enemy = 6, false, nil, false, true
    raider.range = 500
end
if policy == "staymetal" or policy == "stayonly" then
    local rebalance = helper(assign, "rebalance")
    local function check(release)
        rebalance(view, memory, {[2]=worker})
        assert(stopped == release)
        assert((rm.lists.idle[1] == 2) == release)
        assert((worker.action == "gather") == not release)
    end
    setup()
    check(false)
    setup()
    rm.wanted.food = 1
    check(policy == "stayonly")
    for _, change in ipairs({
        function() count = 7 end,
        function() worker.waiting = true end,
        function() view.stock.wood = 999 end,
        function() rm.danger = {{x=34, y=65}} end,
        function() view.epoch = 1 end,
        function() memory.t.island = true end,
        function() rm.wanted.iron = 1 rm.lists.iron = {1,3,2} end,
    }) do
        setup()
        change()
        check(true)
    end
else
    assert(policy == "firewatch" or policy == "crossfire")
    local fallback = helper(assign, "assign_idle_gatherers")
    function R.find_forest_target() return tree end
    function R.find_resource_target(_, _, kind)
        if alternate and kind == "iron" then return mine end
    end
    function R.send_to_gather(_, id, site)
        assert(id == 2 and sent == nil)
        sent = site.id
        return true
    end
    local function run()
        setup()
        rm.wanted.wood = 0
        worker.action = "idle"
    end
    local function check(target)
        fallback(view, memory, {worker})
        assert(sent == target)
    end
    run()
    if policy == "firewatch" then check(325) else check(nil) end
    run()
    alternate = true
    check(policy == "firewatch" and 325 or 246)
    for _, change in ipairs({
        function() raider.range = 499 end,
        function() enemy = false end,
        function() view.stock.wood = 999 end,
        function() rm.wanted.wood = 1 end,
        function() rm.danger = {{x=34, y=65}} end,
        function() worker.x, worker.y = 43, 67 end,
        function() view.epoch = 1 end,
        function() memory.t.deathmatch = true end,
    }) do
        run()
        change()
        check(325)
    end
end
print("Classic worker transfer checks passed for " .. policy)
