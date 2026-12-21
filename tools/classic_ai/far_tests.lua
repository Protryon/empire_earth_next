-- Run from the repository root with Lua 5.4 or newer. When every known
-- food source is unsafe, Classic looks farther out and then explores.
local root = "data/ai/classic_lua/"
local function load_classic(module)
    local value = dofile(root .. module .. ".lua")
    package.loaded["classic_lua." .. module] = value
    return value
end

local function helper(parent, name)
    for i=1,math.huge do
        local key, fn = debug.getupvalue(parent, i)
        assert(key, name)
        if key == name then return fn end
    end
end

ai = {}
local records, known, gathered, explored = {}, {}, {}, {}
local classes = {deer={family=0x11, attack=0}, boar={family=0x11, attack=4}}
function ai.class(name) return classes[name] or {} end
function ai.unit(id) return records[id] end
function ai.reach() return true end
function ai.gatherers() return {} end
function ai.keys(t)
    local a = {}
    for k in pairs(t) do a[#a+1] = k end
    table.sort(a)
    return a
end
function ai.gather(ids, target)
    gathered[#gathered+1] = {ids[1], target}
    return "ok"
end
function ai.explore(ids) explored[#explored+1] = ids[1] end
function ai.stop() end

local T = load_classic("tune")
local C = T.C
local R = load_classic("resource")
package.loaded["classic_lua.ferry"] = {
    busy=function() return false end, due=function() return false end, water_map=function() return false end}
local E = load_classic("econ")

-- The test map: what the seat has explored, sorted by distance as the
-- engine's query is.
function ai.resources(q)
    local out = {}
    for _, id in ipairs(known) do
        local u = records[id]
        if u.kind == q.kind and R.d2(u.x, u.y, q.near[1], q.near[2]) <= q.near[3] * q.near[3] then
            out[#out+1] = id
        end
    end
    table.sort(out, function(a, b)
        local ua, ub = records[a], records[b]
        return R.d2(ua.x, ua.y, q.near[1], q.near[2]) < R.d2(ub.x, ub.y, q.near[1], q.near[2])
    end)
    return out
end
local enemy = {}
function R.enemy_near(x, y) return enemy[x .. "," .. y] == true end

local view = {time=60000, epoch=0, town_x=20, town_y=20, stock={food=0, wood=200, stone=0, gold=0, iron=0}}
local function fresh()
    return {cp={}, t={difficulty=1, personality={}, behavior={drop_off_distance=6, mining_limit=6}}}
end
local function place(id, kind, type, x, y)
    records[id] = {id=id, kind=kind, type=type, x=x, y=y, amount=300}
    known[#known+1] = id
end

-- The home patch is under enemy watch, game that fights back and fish do
-- not count, and the next patch lies beyond the first search radius.
place(1, "food", C.forage_bush, 26, 20)
enemy["26,20"] = true
place(2, "food", "boar", 30, 20)
place(3, "food", C.fish, 22, 24)
place(4, "food", C.forage_bush, 20, 75)
local m = fresh()
R.begin_step(view)
assert(R.find_far_target(view, m, "food", records[1]) == nil, "nothing safe within the first radius")
assert(R.state(m).far.food == R.FAR_START + R.FAR_STEP, "the radius grows after an empty pass")
R.begin_step(view)
assert(R.find_far_target(view, m, "food", records[1]) == nil)
R.begin_step(view)
assert(R.find_far_target(view, m, "food", records[1]).id == 4, "the far patch is found once the radius reaches it")
place(5, "food", "deer", 20, 30)
R.begin_step(view)
assert(R.find_far_target(view, m, "food", records[1]).id == 5, "the nearest safe source comes first")
R.far_reset(m, "food")
assert(R.state(m).far.food == nil)
place(6, "stone", "mine", 20, 100)
for _ = 1, 4 do
    R.begin_step(view)
    assert(R.find_far_target(view, m, "stone", records[1]) == nil)
end
R.begin_step(view)
assert(R.find_far_target(view, m, "stone", records[1]).id == 6, "minerals use the same search")
print("Classic far resource search checks passed")

-- In the spear opening a seat whose only known food is unsafe sends one
-- citizen exploring, keeps it exploring, and sends gatherers to the first
-- safe source it finds.
local assign = helper(E.update, "assign_gatherers")
-- (the opening's own home scout and hunt are not under test here)
package.loaded["classic_lua.spears"] = {home=function() end}
function E.coast_boats_wanted() return 0 end
function R.find_farm() return nil end
function R.farms() return {} end
function R.find_mines() return {} end
function R.find_forest_target() return {id=50, kind="wood", x=18, y=20} end
local citizens = {101, 102, 103}
local actions = {[101]="idle", [102]="idle", [103]="idle"}
function R.refresh_lists(memory)
    local rm = R.state(memory)
    for _, id in ipairs(citizens) do
        local listed = false
        for _, key in ipairs({"idle", "food", "wood", "stone", "gold", "iron"}) do
            for _, v in ipairs(rm.lists[key]) do listed = listed or v == id end
        end
        if not listed then R.add_gatherer(rm, id, "idle") end
    end
    return citizens
end
function ai.get(ids, _)
    local cols = {action={}, target={}, category={}, x={}, y={}, gathers={}, inside={}, waiting={}, id={}}
    for k, id in ipairs(ids) do
        cols.action[k], cols.category[k], cols.x[k], cols.y[k], cols.id[k] = actions[id], "citizen", 20, 21, id
    end
    return cols
end
known = {1, 2, 3}
for _, id in ipairs(citizens) do records[id] = {id=id, x=20, y=21} end
m = fresh()
m.spears = {}
local rm = R.state(m)
rm.wanted.food = 3
R.begin_step(view)
assign(view, m)
assert(#explored == 1 and explored[1] == 103, "one citizen explores when no safe food is known")
assert(#gathered == 2 and gathered[1][2] == 50 and gathered[2][2] == 50, "the others keep cutting wood")
actions[101], actions[102], actions[103] = "gather", "gather", "explore"
rm.lists.wood, rm.lists.idle = {101, 102}, {103}
gathered, explored = {}, {}
view.time = view.time + 10000
R.begin_step(view)
assign(view, m)
assert(#explored == 0 and #gathered == 0, "the explorer keeps exploring")
place(7, "food", C.forage_bush, 60, 60)
R.state(m).far.food = R.FAR_MAX
view.time = view.time + 10000
R.begin_step(view)
assign(view, m)
assert(#gathered == 1 and gathered[1][1] == 103 and gathered[1][2] == 7, "the explorer gathers the food it found")
assert(#explored == 0)
print("Classic exploration for food checks passed")
