-- Run with a prepared tower_fire directory. One worker and a tower
-- face a raider. Only the worker's health is at risk in this exchange.
local units = {
    {id=1, player=1, x=0, y=0, category="citizen", hp=100, attack=1},
    {id=2, player=1, x=5, y=0, category="building", type="b_guard_tower", hp=3000, attack=2},
    {id=3, player=2, x=0, y=1, category="soldier", hp=100, attack=1},
}
local decision
local resources = {
    d2=function(x, y, a, b) return (a-x)^2+(b-y)^2 end,
    state=function(m) return m.rm end,
    add_idle_batch=function() end,
    drops=function() return {} end,
}
local env = {
    require=function(name) assert(name == "classic_lua.resource") return resources end,
    ai={
        unit=function(id) return units[id] end,
        units=function(q)
            if q.category == "building" then return {2} end
            if q.category == "citizen" then return {1} end
            return {}
        end,
        seen=function() return {3} end,
        keys=function(t) local ids={} for id in pairs(t) do ids[#ids+1]=id end return ids end,
        attack=function(ids, target) assert(ids[1] == 1 and target == 3) decision="fight" end,
        move=function(ids, x, y) assert(ids[1] == 1 and x == units[2].x and y == 0) decision="run" end,
    },
}
local function test(folder, hp, distance, expected)
    local m = assert(loadfile(folder.."/classic_lua/militia.lua", "t", setmetatable(env, {__index=_G})))()
    local memory = {me=1, town_x=30, town_y=1, t={personality={militia=true, militia_towers=true}}, rm={}}
    units[2].x, units[3].hp, decision = distance, hp, nil
    m.on_events(memory, {{kind="attacked", unit=1, attacker=3}}, 0)
    assert(decision == expected, tostring(decision).." expected "..expected)
end
local candidate = assert(arg[1])
test("data/ai", 201, 5, "fight")
test(candidate, 201, 5, "run")
test(candidate, 200, 5, "fight")
test(candidate, 200, 13, "run")
