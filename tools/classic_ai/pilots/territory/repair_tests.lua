-- Run with Lua from the repository root. Pass the test policy
-- (long_walk or outpost) and the corresponding civ.lua after patching.
local policy = assert(arg[1])
assert(policy == "outpost" or policy == "long_walk")
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
for _, name in ipairs({"build","units","research"}) do package.loaded["classic_lua." .. name] = {} end
local V = dofile(assert(arg[2]))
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
print("Classic repair checks passed for "..policy)
