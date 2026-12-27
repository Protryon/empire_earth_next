-- Exercise the last leg of a Classic town attack through the real judge.
package.path = "data/ai/?.lua;" .. package.path
local A = arg[1] and dofile(arg[1]) or require("classic_lua.army")
local G = require("lib.groups")
local ERA = require("lib.era")

local push
if A.follow_push then
    package.loaded["classic_lua.army"] = A
    push = require("classic_lua.strategy").push
else
    -- Earlier pilot source embedded this order in army.step.
    for i = 1, math.huge do
        local name, fn = debug.getupvalue(A.step, i)
        assert(name, "missing push_step")
        if name == "push_step" then push = fn; break end
    end
end
-- Also run the original hidden-unit cases against the frozen safesweep recipe.
local focus = not arg[1] or arg[2] == "focus"
local moves, stopped, released, calls, attacked
local function start(o)
    moves, stopped, released, calls, attacked = {}, nil, nil, 0, 0
    local view = {time = 6000000, era = o.era or ERA.bronze, town_x = 10, town_y = 30,
                  threat_strength = o.threat or 0}
    local players = {{id = 1, enemy = false, me = true, alive = true},
        {id = 2, enemy = true, alive = not o.defeated},
        {id = 3, enemy = true, alive = o.multiple or false}}
    ai = {
        time = function() return view.time end,
        keys = function(t) return t[1] and {1} or {} end,
        used = function() return o.busy and 710 or 0, 1000 end,
        players = function() return players end,
        map = function() return {width = o.width or 116, height = 116} end,
        tile = function(x, y)
            calls = calls + 1
            return {visible = x == 4 or o.clear, explored = x ~= 12}
        end,
        reach = function(x, y, tx, ty)
            assert(x == view.town_x and y == view.town_y)
            return ty ~= 4
        end,
        memory = function(q)
            assert(q.player == 2 and q.limit == (focus and 2 or 1))
            if o.contact then
                local m = {id = 51, building = o.structure}
                return o.more and {m, {id = 52}} or {m}
            end
            return o.known and {{type = "b_settlement"}} or {}
        end,
        seen = function(q)
            if q.armed then
                assert(q.player == 2 and q.limit == 3)
                return o.armed or {}
            end
            assert(q.player == 2)
            if q.category == "building" then
                assert(q.limit == 1)
                return o.building and {52} or {}
            end
            assert(q.limit == (focus and 2 or 1))
            if o.contact then return o.visible or {51} end
            return o.seen and {51} or {}
        end,
        unit = function(id)
            assert(id == 51)
            if not o.hidden then
                return {id = id, type = "s03_copper_frigate", player = o.owner or 2, attack = o.attack or 8,
                        x = 24, y = o.far and 4 or 44, inside = o.inside}
            end
        end,
        attack = function(ids, target)
            assert(#ids == 24 and target == 51)
            attacked = attacked + 1
            return o.refused and "refused" or "ok"
        end,
        move = function(ids, x, y)
            assert(x ~= 4 and x ~= 12 and y ~= 4)
            assert(#ids == 2 and ids[1] == #moves * 2 + 1 and ids[2] == ids[1] + 1)
            moves[#moves + 1] = {x, y}
            return o.refused and "refused" or "ok"
        end,
        stop = function(ids) stopped = #ids end,
        release = function(ids) released = #ids end,
    }
    local a = {search_start = o.first}
    local g = G.create(a, {task = "push", role = "push", target = o.target or 2})
    g.state, g.push_n, g.push_sent = "arrived", o.sent or 24, view.time - 100000
    for i = 1, (o.left or g.push_n) do g.units[i] = i end
    if o.unrecorded then g.push_n = nil end
    local memory = {army = a}
    push(view, memory)
    return g, view, memory
end

for _, case in ipairs({
    {threat = 1}, {era = ERA.copper}, {sent = 19}, {left = 23}, {busy = true}, {target = 0},
    {known = true}, {seen = true}, {multiple = true}, {defeated = true}, {clear = true},
    {unrecorded = true},
}) do
    local g, _, memory = start(case)
    assert(#moves == 0 and not g.manual and not g.search_end)
    assert(stopped == #g.units and released == stopped and not G.role(memory.army, "push"))
end
local g = start({refused = true})
assert(#moves == 12 and not g.search_end and stopped == 24 and released == 24)
start({width = 1024})
assert(calls <= 400)
local rotated = start({first = 1})
assert(rotated.manual and moves[1][1] == 28 and moves[1][2] == 12)
for _, reason in ipairs({"time", "threat", "loss", "town", "force"}) do
    local o = {armed = {50}}
    local party, view, memory = start(o)
    assert(#moves == 12 and moves[1][1] == 20 and moves[1][2] == 12 and calls <= 400)
    assert(memory.army.search_start == 12 and party.manual and party.search_end == view.time + 150000)
    view.time = view.time + A.PUSH.judge_ms
    push(view, memory)
    assert(not released and #moves == 12)
    view.time = view.time + A.PUSH.judge_ms
    if reason == "time" then view.time = party.search_end
    elseif reason == "threat" then view.threat_strength = 10
    elseif reason == "town" then o.building = true
    elseif reason == "force" then o.armed = {50, 51, 52}
    else table.remove(party.units) end
    push(view, memory)
    assert(#moves == 12 and stopped == #party.units and released == stopped)
    assert(not G.role(memory.army, "push") and not memory.army.push_hold)
end
if focus then
    for _, o in ipairs({
        {visible = {}}, {visible = {52}}, {visible = {51, 52}}, {more = true}, {structure = true},
        {far = true}, {owner = 1}, {attack = 0}, {inside = 7}, {hidden = true}, {threat = 1},
        {era = ERA.copper}, {multiple = true}, {left = 23}, {refused = true},
    }) do
        o.contact = true
        local party = start(o)
        assert(attacked == (o.refused and 1 or 0))
        assert(#moves == 0 and not party.search_end and released == #party.units)
    end
    for _, reason in ipairs({"hidden", "converted", "inside", "town", "time", "loss", "force", "home"}) do
        local o = {contact = true}
        local party, view, memory = start(o)
        assert(party.search_target == 51 and party.manual and party.search_end == view.time + 150000)
        view.time = view.time + A.PUSH.judge_ms
        push(view, memory)
        assert(#moves == 0 and attacked == 1 and not released)
        view.time = view.time + A.PUSH.judge_ms
        if reason == "hidden" then o.hidden = true
        elseif reason == "converted" then o.owner = 1
        elseif reason == "inside" then o.inside = 7
        elseif reason == "town" then o.building = true
        elseif reason == "time" then view.time = party.search_end
        elseif reason == "force" then o.armed = {50, 51, 52}
        elseif reason == "home" then view.threat_strength = 5
        else table.remove(party.units) end
        push(view, memory)
        assert(attacked == 1 and stopped == #party.units and released == stopped)
        assert(not G.role(memory.army, "push") and not memory.army.push_hold)
    end
end
print("Classic town search checks passed")
