-- With no arguments exercise the shipping policy. Historical trials
-- pass the policy (long_walk or outpost) and the patched civ.lua.
local policy = arg[1] or "outpost"
assert(policy == "outpost" or policy == "long_walk")
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
for _, name in ipairs({"build","units","research"}) do package.loaded["classic_lua." .. name] = {} end
local V = dofile(arg[2] or root .. "civ.lua")
local function helper(fn, name)
    for i = 1, math.huge do
        local key, v = debug.getupvalue(fn, i)
        assert(key, name)
        if key == name then return v end
    end
end
local repair = helper(V.update, "repair_buildings")
local records, enemies, orders, road
local view = {time=1,town_x=10,town_y=10,epoch=2}
local memory = {t={}}
ai = {}
function ai.unit(id) return records[id] end
function ai.class(kind) return {size=1,domain=kind=="plane" and "air" or "land"} end
function ai.reach(x,y,tx,ty) return ty ~= 16 end
function ai.route(x,y,tx,ty)
    assert(x and y and tx and ty)
    if not road then return nil end
    if type(road) == "table" then return road end
    return {{tx,ty}}
end
local function matches(q,u)
    if q.category and q.category ~= u.category or q.idle and not u.idle or q.built and not u.built then return false end
    local p = q.near
    return not p or R.d2(p[1],p[2],u.x,u.y) <= p[3]*p[3]
end
function ai.units(q)
    local ids = {}
    for id,u in ipairs(records) do
        if not enemies[id] and matches(q,u) then ids[#ids+1] = id end
    end
    return ids
end
function ai.seen(q)
    assert(q.enemy and q.armed)
    local ids = {}
    for id,u in ipairs(records) do
        if enemies[id] and matches(q,u) then ids[#ids+1] = id end
    end
    return ids
end
function ai.repair(ids, target)
    assert(#ids == 1)
    orders[#orders+1] = {worker=ids[1],target=target}
end
local function add(group,kind,x,y,enemy)
    local id = #records+1
    local u = {id=id,category=group,type=kind,x=x,y=y or 10,attack=5,range=400,built=true,hp=100,hp_max=100}
    enemies[id], records[id] = enemy, u
    return u
end
local function raid(x,n)
    for _=1,n do add("soldier","armed",x,10,true) end
end
local function tower(x)
    return add("building","b_guard_tower_copper",x)
end
local function reset()
    records,enemies,road = {},{},true
    view.epoch,view.town_x,memory.t.deathmatch = 2,10,false
    add("building","b_settlement",42).hp = 60
    add("citizen","worker",10).idle = true
end
local function check(n,target)
    orders={}
    view.time=view.time+31000
    R.begin_step(view)
    repair(view,memory)
    assert(#orders==n, "expected "..n.." repairs, got "..#orders)
    if target then assert(orders[1].target==target and orders[1].worker==2) end
end
reset()
check(1,1)
raid(42,3)
check(0)
-- A tower at the mine, an exposed walk.
tower(42)
check(0)
-- The soldiers can cover it even while the route is open.
add("soldier","armed",40)
add("soldier","plane",41)
add("soldier","armed",42,16)
add("soldier","armed",41).inside=true
check(0)
add("soldier","armed",40)
check(1,1)
-- Cover every segment. Remove a middle tower and repeat.
reset()
raid(42,7)
for x=10,42,8 do tower(x) end
check(1,1)
road=false
check(0)
road=true
records[#records-2].built=false
check(0)
-- An idle worker skipped for one repair can still do the next.
local local_job = add("building","b_house",11)
local_job.hp=50
check(1,local_job.id)
-- Close work, the opening and Deathmatch retain their existing behavior.
reset()
raid(42,10)
records[2].x = 42 - (policy=="long_walk" and 12 or 8)
check(1,1)
records[2].x = records[2].x-1
check(0)
view.epoch=1
check(1,1)
view.epoch,memory.t.deathmatch=3,true
check(1,1)
memory.t.deathmatch,view.town_x=false,-1
check(1,1)
-- A hostile crossing with nobody at the destination.
reset()
raid(26,2)
check(policy=="outpost" and 0 or 1)
tower(42)
check(1,1)
-- A town-edge job inside the outpost radius.
reset()
records[1].x=34
raid(34,2)
check(policy=="outpost" and 1 or 0)

if policy == "outpost" then
    -- A crossing only endangers the citizen who actually walks through it.
    reset()
    raid(26, 2)
    check(0)
    records[2].x = 33
    check(0)
    records[2].x, records[2].y = 42, 24
    check(1, 1)
    -- A bend in the reported path can avoid the same force.
    records[2].x, records[2].y = 10, 10
    road = {{10, 24}, {42, 24}, {42, 10}}
    check(1, 1)
    road = nil
    check(1, 1)
    raid(42, 2)
    check(0)
    -- Loss of the tower or departure of the staged guard changes the
    -- next decision, even when another defender stays at the settlement.
    reset()
    raid(42, 2)
    local t = tower(42)
    local soldier = add("soldier", "armed", 41)
    check(1, 1)
    soldier.x = 18
    check(0)
    soldier.x, t.built = 41, false
    check(0)
    t.built = true
    check(1, 1)
    -- Only two towers count toward the local odds. A separate chain
    -- from home can still justify a new trip despite those odds.
    reset()
    raid(42, 3)
    for x = 41, 43 do tower(x) end
    check(0)
    for x = 10, 34, 8 do tower(x) end
    check(1, 1)
    road = {{10, 24}, {42, 24}, {42, 10}}
    check(0)
    -- An unarmed enemy or a worker does not make a route hostile.
    reset()
    add("soldier", "unarmed", 42, 10, true).attack = 0
    add("citizen", "worker", 42, 10, true)
    add("boat", "fishing_boat", 42, 10, true)
    check(1, 1)
    raid(42, 4)
    view.town_x = -1
    check(1, 1)
end
print("Classic repair checks passed for "..policy)
