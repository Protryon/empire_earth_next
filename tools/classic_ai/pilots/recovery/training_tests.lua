-- Pass a pilot units.lua and the name of the training rule.
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local U = dofile(assert(arg[1]))
local mode = assert(arg[2])
local core = mode == "corehire" or mode == "exitsolo" or mode == "safebatch"
assert(mode == "evacbirth" or mode == "shelterjobs" or mode == "hireodds" or core)
local C = T.C
local view, memory, sites, threat, sent, target, scans, reject, hires
local guards, enemies
local function setup()
    view = {time=100000, epoch=2, population=80, population_cap=540, town_x=10, town_y=17}
    memory = {militia={home_evacuation=95000}, t={personality={demand_split=true}}}
    R.state(memory)
    U.state(memory).enabled = true
    sites, threat, reject, hires = {}, {[11]=true}, false, 0
    guards, enemies = {}, {901,902,903,904,905}
    for _, id in ipairs({33, 22, 11, 44}) do
        sites[id] = {id=id, type="center", x=id, y=15, queue=0, built=id~=44}
    end
    R.begin_step(view)
end
ai = {
    unit=function(id) return sites[id] end,
    units=function(q)
        if q.category == "soldier" then
            assert(q.limit == #enemies)
            if core then assert(q.near[2] == 17 and q.near[3] == 12)
            else assert(q.near[2] == 16 and q.near[3] == 8) end
            return guards
        end
        if q.type == "center" or q.category == "building" then return {33,22,11,44} end
        return {}
    end,
    seen=function(q)
        if q.near[3] == 12 then
            assert(core and q.enemy and q.armed and q.near[1] == 10 and q.near[2] == 17)
            return enemies
        end
        scans = scans + 1
        assert(q.enemy and q.armed and q.near[2] == 16 and q.near[3] == 8)
        local id = q.near[1] - 1
        assert(sites[id].built)
        if type(threat[id]) == "table" then return threat[id] end
        return threat[id] and enemies or {}
    end,
    train=function(id, class, n)
        assert(n == 1 and sites[id].built)
        if reject then return "failed" end
        sent[#sent+1] = id
        hires = hires + 1
        return "ok"
    end,
}
function R.class_of(kind) assert(kind == "center") return {size=3} end
function U.class_tech(_, class)
    if class == C.citizen then return {id=1074, producers={"center"}, epoch=0} end
    if class == C.female_citizen then return {id=1451, producers={"center"}, epoch=0} end
    if class == "soldier" then return {id=2500, producers={"center"}, epoch=0} end
end
function U.ledger_cost() return {food=50} end
U.cost = U.ledger_cost
function U.can_afford() return true end
function U.workers() return 60 end
function U.wanted_citizens() return target end

local function update(time, missing, expected)
    target, sent, scans = 60 + missing, {}, 0
    view.time = time
    R.begin_step(view)
    U.update(view, memory)
    assert(table.concat(sent, ",") == expected, "got " .. table.concat(sent, ",") .. ", expected " .. expected)
    local pending = memory.um.waiting[C.citizen] or 0
    -- This fixture earns no income. Paid orders still contribute to
    -- the needs ledger until the resource manager credits a delivery.
    assert(memory.rm.needs.food == 50 * (hires + pending), "lost track of requests")
    return scans
end

setup()
assert(update(124999, 5, mode == "safebatch" and "22,33" or "22,33,22,33,22") == 3)
setup()
assert(update(125000, 4, "11,22,33,11") == 0)
setup()
memory.militia = nil
assert(update(100000, 1, "11") == 0)
for _, key in ipairs({"deathmatch", "island", "planets"}) do
    setup()
    memory.t[key] = true
    assert(update(100000, 1, "11") == 0)
end
setup()
view.epoch = 1
assert(update(100000, 1, "11") == 0)
setup()
memory.t.personality.demand_split = false
assert(update(100000, 1, "11") == 0)
setup()
U.request(view, memory, "soldier", 2)
assert(update(100000, 0, "11,22") == 0)
if mode == "safebatch" then
    setup()
    update(100000, 8, "22,33")
    assert(memory.um.waiting[C.citizen] == 6)
    -- Having a clear site matters even if it is currently busy.
    sites[22].producing, sites[22].queue = 1074, 1
    sites[33].producing, sites[33].queue = 1451, 1
    update(101000, 8, "")
    assert(memory.um.waiting[C.citizen] == 6)
    -- During a complete encirclement, keep one replacement coming.
    threat = {[11]=true, [22]={901,902}, [33]={903}}
    update(102000, 8, "")
    sites[22].producing, sites[22].queue = nil, 0
    update(103000, 8, "")
    sites[33].producing, sites[33].queue = nil, 0
    update(104000, 8, "33")
    -- Keep the original ordering among equally exposed producers.
    threat[22] = {902}
    update(105000, 5, "22")
    assert(memory.um.waiting[C.citizen] == 4)
    threat = {}
    update(106000, 4, "11,22,33,11")
    setup()
    reject = true
    update(100000, 4, "")
    assert(memory.um.waiting[C.citizen] == 4)
    reject = false
    sites[33].built = false
    update(101000, 4, "22")
    guards = {1,2,3,4,5}
    update(102000, 3, "11,22,11")
    print("Classic training checks passed for " .. mode)
    return
end
setup()
sites[22].queue = 2
update(100000, 3, "33,22,33")
setup()
threat[22] = true
update(100000, 3, "11,22,33")
threat[33] = true
update(101000, 3, "11,22,33")
setup()
sites[33].built = false
assert(update(100000, 4, "11,22,11,22") == 0)
setup()
reject = true
update(100000, 3, "")
assert(memory.um.waiting[C.citizen] == 3)
reject = false
update(101000, 3, "22,33,22")

-- A paid recruit of either type keeps the long batch active. Recheck
-- the current threat when the next batch starts, then allow expiry.
setup()
update(100000, 4, "22,33,22,33")
sites[22].producing, sites[22].queue = 1451, 1
for t = 110000, 170000, 10000 do update(t, 4, "") end
sites[22].producing, sites[22].queue = nil, 0
threat = {[22]=true}
update(171000, 4, mode ~= "evacbirth" and "11,33,11,33" or "11,22,33,11")
update(201000, 2, "11,22")
if mode == "hireodds" or core then
    setup()
    guards = {1,2,3,4,5}
    update(100000, 3, "11,22,33")
    setup()
    enemies = {901,902,903,904}
    update(100000, 3, "11,22,33")
    setup()
    guards = {1,2,3,4}
    update(100000, 1, "22")
end
if mode == "hireodds" then
    setup()
    threat = {[33]=true}
    update(100000, 2, "11,22")
    assert(not memory.um.sheltered_until)
elseif core then
    setup()
    view.town_x = -1
    assert(update(100000, 3, "11,22,33") == 0)
    setup()
    enemies = {}
    assert(update(100000, 2, "11,22") == 0)
    setup()
    sites[33].built = false
    update(100000, 1, mode == "exitsolo" and "22" or "11")
    setup()
    sites[33].built = false
    sites[22].queue = 1
    update(100000, 1, "11")
end
print("Classic training checks passed for " .. mode)
