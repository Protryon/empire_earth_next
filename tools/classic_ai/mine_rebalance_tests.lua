-- A second job must justify breaking a miner's accepted trip.
package.path = "data/ai/?.lua;" .. package.path
local R = require("classic_lua.resource")
local E = require("classic_lua.econ")
local D = require("classic_lua.dispatch")
local ERA = require("lib.era")

local function helper(parent, name)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(parent, i)
        assert(key, name)
        if key == name then return value end
    end
end
local rebalance = helper(helper(E.update, "assign_gatherers"), "rebalance")
local function check(opts, expected)
    local view = {time=40000, era=opts.era or ERA.copper}
    R.begin_step(view)
    local kind = opts.kind or "iron"
    local memory = {t={personality={moves_per_cycle=3, demand_split=true}, island=opts.island}, spears={}}
    local rm = R.state(memory)
    rm.lists[kind], rm.lists.idle = {11,12,13}, {20}
    rm.wanted.food, rm.wanted.wood = 1, opts.wood or 0
    rm.mine_orders = {[11]=316,[12]=316,[13]=316}
    if opts.unconfirmed then rm.mine_orders[13] = nil end
    local records = {}
    for _,id in ipairs(rm.lists[kind]) do
        records[id] = {id=id, category="citizen", action="gather", target=316}
    end
    records[13].action, records[13].waiting = opts.action or "gather", opts.waiting
    records[13].target = opts.target or 316
    records[20] = {id=20, category=opts.category or "citizen", action=opts.job or "idle", inside=opts.inside}
    if opts.claim then D.claim_crew({20}, "repair", 41) end
    if opts.ferry then memory.ferry = {trip={busy={[20]=true}}} end
    local stopped = 0
    ai = {}
    function ai.gatherers() return {[316]=3}, {[11]=316,[12]=316,[13]=316} end
    function ai.unit(id)
        if id==316 then return {id=id,kind=kind} end
        return records[id]
    end
    function ai.stop(ids)
        assert(#ids==1 and ids[1]==13-stopped)
        stopped = stopped+1
        return "ok","none",1
    end
    rebalance(view,memory,records)
    assert(stopped==expected, stopped)
    assert(#rm.lists[kind]==3-expected and #rm.lists.idle==1+expected)
    if expected==0 then assert(rm.mine_orders[13]==316)
    else assert(rm.mine_orders[13]==nil and records[13].action=="idle") end
end

check({},0)
check({kind="gold",action="move",era=ERA.bronze},0)
-- There are two vacancies. Stop one of the two surplus workers.
check({wood=1},1)
check({wood=2},2)
check({inside=120},1)
check({category="boat"},1)
check({claim=true},1)
check({ferry=true},1)
check({job="build"},1)
check({target=45},1)
check({waiting=true},1)
check({unconfirmed=true},1)
check({era=ERA.stone},2)
check({island=true},2)
print("Classic mine reassignment tests passed")
