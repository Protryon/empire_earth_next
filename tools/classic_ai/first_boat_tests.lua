-- A completed dock can take an order and block the first boat indefinitely.
package.path = "data/ai/?.lua;" .. package.path
local T = require("classic_lua.tune")
local ERA = require("lib.era")
local P = require("classic_lua.purchasing")
local R = require("classic_lua.resource")
local B = require("classic_lua.build")
local U = require("classic_lua.units")

local view = {time=0, era=ERA.stone, epoch=1, population=30, population_cap=500, boats=0}
local boat, ship = T.boat(view), "s02_stone_frigate_war_raft"
local tree = {byId={[2000]={makes=boat}, [2001]={makes=ship}}}
local dock = {x=49, y=19, id=7, producing=2000}
local deleted, refuse = 0, false
ai = {}
function ai.keys(t)
    local keys = {}
    for k in pairs(t) do keys[#keys+1] = k end
    return keys
end
function ai.units(filter)
    if filter.category then return {} end
    assert(filter.type == T.C.dock and filter.built)
    return {dock.id}
end
function ai.unit(id) assert(id == dock.id) return dock end
function ai.class(name) return {category=name == boat and "boat" or "ship"} end
function ai.delete(ids)
    assert(#ids == 1 and ids[1] == dock.id)
    if refuse then return "failed" end
    deleted = deleted + 1
    return "ok"
end
function U.tree() return tree end
function P.opening_boats() end

local function start()
    local memory = {t={epoch_count=15}, spears={}}
    local rm = R.state(memory)
    rm.next_dock_check, rm.settle_enabled = math.huge, false
    view.population, view.boats, dock.producing, deleted, refuse = 30, 0, 2000, 0, false
    return memory
end
local function check(memory, ms)
    view.time = ms
    P.food_and_mines(view, memory, {})
    return B.stalled_site(view, memory, T.C.dock, 49, 19)
end

local m = start()
assert(not check(m, 0) and not check(m, 270000))
refuse = true
assert(not check(m, 300000) and deleted == 0)
refuse = false
assert(check(m, 330000) and deleted == 1)
assert(not B.stalled_site(view, m, T.C.dock, 54, 19))

-- The population limit can explain a completed boat waiting to launch.
m = start()
check(m, 0)
view.population = 498
assert(not check(m, 300000))
view.population = 30
assert(not check(m, 330000) and deleted == 0)

-- Change of item or idle time breaks the evidence of a blocked launch.
for _, item in ipairs({false, 2001}) do
    m = start()
    check(m, 0)
    dock.producing = item or nil
    check(m, 300000)
    assert(not check(m, 600000))
    dock.producing = 2000
    assert(not check(m, 630000) and deleted == 0)
end

-- A later loss cannot turn a productive mainland dock into a failed opening.
m = start()
check(m, 0)
view.boats = 1
check(m, 30000)
view.boats = 0
check(m, 60000)
assert(not check(m, 360000) and deleted == 0)
m = start()
m.spears = nil
check(m, 0)
assert(not check(m, 300000) and deleted == 0)

-- A missing foundation and a blocked builder count toward the same
-- site limit. One failure still allows another attempt at that site.
m = start()
local bm = B.state(m)
local function receipt(id) bm.last_dock = {id=id, x=36, y=32} end
function ai.unit(id) if id == 7 then return dock end end
view.time = 800000
receipt(7)
B.verify_dock(view, bm)
assert(not bm.last_dock and not bm.stalls)
receipt(8)
B.verify_dock(view, bm)
B.verify_dock(view, bm)
assert(not B.stalled_site(view, m, T.C.dock, 36, 32))
B.record_stall(view, bm, T.C.dock, 36, 32)
assert(B.stalled_site(view, m, T.C.dock, 36, 32))
assert(not B.stalled_site(view, m, T.C.dock, 39, 32))
assert(not B.stalled_site(view, m, T.C.navy_yard, 36, 32))
view.time = view.time + B.STALL_MEMORY_MS + 1
receipt(9)
B.verify_dock(view, bm)
assert(not B.stalled_site(view, m, T.C.dock, 36, 32))
receipt(10)
B.verify_dock(view, bm)
assert(B.stalled_site(view, m, T.C.dock, 36, 32))
print("Dock receipts, blocked exits, population room and fleet losses checked")
