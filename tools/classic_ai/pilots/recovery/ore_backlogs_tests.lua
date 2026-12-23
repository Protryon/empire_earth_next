-- Run the actual production loop with two Temples and a temporarily idle gold mine.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local U = dofile(assert(arg[1]))
package.loaded["classic_lua.units"] = U
local share, orders, refused, queues, view, memory, um, traces
local goal = {food=2640, gold=1320, iron=1320}
local price = {priest=125, prophet=200, emissary=100, bow=30}
local write = print
function print(s)
    if s:find("reserve.slots",1,true) then traces[#traces+1] = s end
end
ai = {
    units=function() return {} end,
    get=function() return {} end,
    train=function(id, class, n)
        assert(n == 1 and (id == 3 or id == 5))
        if refused then return "blocked" end
        queues[id] = queues[id]+1
        orders[#orders+1] = class..id
        return "ok"
    end,
}
function U.workers() return 80 end
function U.cost(c) return {gold=assert(price[c])} end
function U.reserve_share() return share, goal end
function U.class_tech() return {id=105, epoch=2} end
function U.producers()
    return {{id=5,queue=queues[5]}, {id=3,queue=queues[3]}}
end
local function setup()
    view = {time=5003747, era=ERA.copper, epoch=2, population_cap=400, population=114,
        army_count=12, stock={food=3250,wood=108,stone=45,gold=1024,iron=1376}}
    memory = {t={cheats={}, personality={demand_split=true,claim_needed=true},epoch_count=4}, civ={advancing=true}}
    um, share = U.state(memory), 1000
    queues, orders, traces, refused = {[5]=0,[3]=0}, {}, {}, false
    R.begin_step(view)
end
local function request(c, n)
    um.req[3][#um.req[3]+1] = {class=c, n=n}
    um.waiting[c] = n
end
local function step()
    U.update(view, memory)
    return table.concat(orders,",")
end
setup()
request("priest",3)
request("prophet",3)
assert(step() == "priest3,priest5", "prepaid an extra Temple order")
assert(um.waiting.priest == 1 and um.waiting.prophet == 3)
assert(#traces == 2 and traces[1]:find("free=2",1,true) and traces[2]:find("free=0",1,true))

-- A freed slot serves the oldest unpaid request. A staffed mine
-- with a short reserve once again protects the entire gold balance.
queues[3] = 0
R.begin_step(view)
assert(step() == "priest3,priest5,priest3")
assert(um.waiting.priest == 0 and um.waiting.prophet == 3)
R.state(memory).lists.gold = {91}
R.begin_step(view)
assert(step() == "priest3,priest5,priest3")
view.stock.gold = goal.gold+600
R.begin_step(view)
assert(step() == "priest3,priest5,priest3,prophet3,prophet5,prophet3")
assert(#um.req[3] == 0 and um.waiting.prophet == 0)

setup()
queues[3] = 1
request("emissary",3)
refused = true
assert(step() == "" and um.waiting.emissary == 3)
refused = false
R.begin_step(view)
assert(step() == "emissary5" and um.waiting.emissary == 2)
setup()
request("bow",3)
assert(step() == "bow3,bow5,bow3")
for _, vary in ipairs({
    function() view.era=ERA.bronze end,
    function() memory.civ.advancing=false end,
    function() memory.t.personality.demand_split=false end,
    function() memory.t.planets=true end,
    function() memory.t.island=true end,
    function() memory.t.deathmatch=true end,
    function() share=999 end,
    function() view.stock.gold=goal.gold+500 end,
}) do
    setup()
    vary()
    request("priest",3)
    assert(step() == "priest3,priest5,priest3" and #traces == 0)
end
write("Checked free, busy and reopened Temple slots, refused orders and protected gold")
