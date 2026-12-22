-- Exercise the repair pass against the three optional repair patches.
local tune = dofile("data/ai/classic_lua/tune.lua")
package.loaded["classic_lua.tune"] = tune
for _, name in ipairs({"units", "build", "research"}) do
    package.loaded["classic_lua." .. name] = {}
end
local sites, enemies, repairs
local R = {
    unit = function(id) return sites[id] end,
    d2 = function(x, y, a, b) return (x - a)^2 + (y - b)^2 end,
    class_of = function() return {size = 2} end,
    memo = function(_, fn) return fn() end,
    enemy_near = function(x, y) return enemies and x == sites[1].x and y == sites[1].y end,
}
package.loaded["classic_lua.resource"] = R
ai = {
    units = function(query)
        if query.category == "building" then return {1, 2} end
        assert(query.category == "citizen")
        return query.idle and {3} or {3, 4}
    end,
    reach = function() return true end,
    repair = function(group, target)
        assert(#group == 1 and group[1] == 3)
        repairs[#repairs + 1] = target
    end,
}
local function upvalue(fn, name)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        assert(key, name)
        if key == name then return value end
    end
end
local function check(file, kind)
    local repair = upvalue(dofile(file).update, "repair_buildings")
    local view = {town_x = 10, town_y = 10, epoch = 2}
    local memory = {t = {}}
    sites = {
        {id = 1, x = 34, y = 9, type = tune.C.hospital, hp = 3, hp_max = 10, built = false},
        {id = 2, x = 15, y = 9, type = tune.C.house, hp = 3, hp_max = 10, built = true},
        {id = 3, x = 9, y = 9},
        {id = 4, action = "build", target = 1},
    }
    local function expect(target)
        repairs = {}
        repair(view, memory)
        assert(#repairs == 1 and repairs[1] == target, kind)
    end
    enemies = true
    if kind == "walls" then
        expect(1) -- a hospital at the same exposed site still gets help
        sites[1].type, sites[1].built = "b_wall_bronze", true
        expect(2)
        sites[1].type = "b_gate_bronze"
        expect(2)
        enemies = false
        expect(1)
        enemies, sites[1].x = true, 33
        expect(1)
        return
    end
    expect(2) -- when held, use that same worker on the next job
    sites[1].x = 33
    expect(1) -- exactly 24 tiles is local
    sites[1].x, sites[1].built = 34, true
    expect(1)
    sites[1].built, memory.t.deathmatch = false, true
    expect(1)
    memory.t.deathmatch, view.epoch = false, 1
    expect(1)
    view.epoch, sites[4].target = 2, 2
    expect(kind == "threat" and 2 or 1)
    sites[4].target, enemies = 1, false
    expect(kind == "staffed" and 2 or 1)
    sites[4].action = "gather"
    expect(1)
end
check(assert(arg[1]), "threat")
check(assert(arg[2]), "staffed")
check(assert(arg[3]), "walls")
print("Classic foundation and wall repair tests passed")
