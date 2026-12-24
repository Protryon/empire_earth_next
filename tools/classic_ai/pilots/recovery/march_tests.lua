-- Pass the candidate groups.lua followed by march, poolstep, stride or backpost.
-- For backpost also supply the candidate army.lua.
package.path = "data/ai/?.lua;" .. package.path
local G = dofile(assert(arg[1]))
local all = assert(arg[2]) ~= "poolstep"
local function get(fn, name, replacement)
    for i = 1, math.huge do
        local n, v = debug.getupvalue(fn, i)
        assert(n, name)
        if n == name then
            if replacement then debug.setupvalue(fn, i, replacement) end
            return v
        end
    end
end
local step = get(G.step, "group_step")

local now, moves, x, foe, action, refusal
ai = {
    me=function() return 2 end,
    time=function() return now end,
    seen=function() return foe and {8} or {} end,
    unit=function(id)
        if id == 8 then return {id=id, player=1, x=x+1, y=41, hp=50, attack=8, type="inf", category="soldier"} end
        return {id=id, player=2, x=x, y=41, hp=65, attack=15, type="inf", category="soldier",
                action=action and action[id]}
    end,
    keys=function(t)
        local ids = {}
        for id in pairs(t) do ids[#ids+1] = id end
        table.sort(ids)
        return ids
    end,
    attack=function(ids, target) assert(target == 8 and #ids == 3) end,
    move=function(ids) assert(#ids == 3) moves = moves+1 return refusal and "refused" or "ok" end,
}
local function check(role, full_post, sea, resume)
    local g = {id=2, task="defend", role=role, sea=sea, x=56, y=41, home_x=56, home_y=41,
               units={2,3,4}, state="moving", state_t=0, way_t=0, radius=12, aims={}}
    now, moves, x, foe = 12000, 0, 28, true
    local function turn()
        step(g, {time=now,town_x=56,town_y=41}, {}, full_post)
        now = now+1000
    end
    turn()
    assert(g.state == "fighting" and moves == 0)
    foe = false
    turn()
    assert(moves == 1 and g.state == (resume and "moving" or "fighting"))
    turn()
    assert(moves == (resume and 1 or 2))
    if resume then
        now = now+10000
        turn()
        assert(moves == 2)
        foe = true
        turn()
        assert(g.state == "fighting" and moves == 2)
        foe, x = false, 55
        turn()
        assert(g.state == "arrived" and moves == 2)
    end
end
if arg[2] == "stride" then
    local g = {id=2, task="defend", role="army", x=56, y=41, home_x=56, home_y=41,
               units={2,3,4}, state="fighting", state_t=0, way_t=0, radius=12, aims={}}
    now, x, moves = 12000, 28, 0
    action = {[2]="move", [3]="move", [4]="move", [5]="move"}
    local function turn(expected)
        step(g, {time=now,town_x=56,town_y=41}, {}, true)
        assert(moves == expected and g.state == "fighting")
        now = now + 1000
    end
    turn(1)
    turn(1)
    turn(1)
    turn(2)
    action[3] = "idle"
    turn(3)
    action[3] = "move"
    g.units[3] = 5
    turn(4)
    x = 29
    refusal = true
    turn(5)
    refusal = false
    turn(6)
    foe = true
    turn(6)
    foe = false
    now = now - 500
    turn(7)
    print("checked exact post repeats")
    return
end
check("pool", true, false, true)
check("army", true, false, all)
check("army", false, false, false)
check("army", false, true, true)
check("raid", true, false, false)
if arg[2] == "backpost" then
    local ERA = require("lib.era")
    package.loaded["lib.groups"] = G
    local army = dofile(assert(arg[3]))
    local update = get(army.step, "update_groups")
    local assignments
    get(update, "assign_task", function() assignments = assignments + 1 end)
    local function review(era, deathmatch, task, mission, delay, final)
        local g = {id=2, role="army", phase="task", mission=mission, task=task, state="fighting",
                   task_check=90000, units={3,4}, x=50, y=41}
        local view = {time=10000, era=era}
        local memory = {t={deathmatch=deathmatch}, army={groups={[2]=g}}}
        assignments = 0
        update(view, memory)
        assert(g.was_fighting and assignments == 0)
        g.state = "moving"
        for _ = 1, 2 do
            view.time = view.time + 1000
            update(view, memory)
            assert(g.was_fighting == delay and assignments == (delay and 0 or 1))
        end
        g.state = "arrived"
        update(view, memory)
        assert(not g.was_fighting and assignments == final)
    end
    review(ERA.copper, false, "defend", 1, true, 1)
    review(ERA.copper, false, "defend", 3, true, 0)
    review(ERA.stone, false, "defend", 1, false, 1)
    review(ERA.copper, true, "defend", 1, false, 1)
end
print("return to guard duty passed for " .. arg[2])
