-- Two escorts meet a patrol beyond a fishing dock. Only the fixture
-- uses the full map. The production controller sees ordinary fog.
local sites = require("island_site")
local spec, sea
local M = {}

function M.configure(settings)
    spec = settings
    sea = require(spec.policy)
    return M
end

function M.init() ai.reflex{militia=false, danger=false} end
function M.micro() return {} end

-- Check room for a four-ship line and an open run between fleets.
local function channel(x, y, dx, dy, body)
    for depth = -2, 10 do
        for i = -2, 2 do
            local t = ai.test_tile(x + depth*dx - i*dy, y + depth*dy + i*dx)
            if not t or t.sea ~= body or (t.terrain ~= 1 and t.terrain ~= 10) then return false end
        end
    end
    return true
end

local function water(dock)
    for r = 6, 32 do
        for _, dir in ipairs({{1,0}, {0,1}, {-1,0}, {0,-1}}) do
            local dx, dy = dir[1], dir[2]
            for n = -r, r, 3 do
                local x, y = dock.x + r*dx - n*dy, dock.y + r*dy + n*dx
                if channel(x, y, dx, dy, dock.sea) then return {x=x, y=y, dx=dx, dy=dy} end
            end
        end
    end
end

local function deploy(m)
    local dock = sites.site(1, 1)
    local line = dock and water(dock)
    if not line then
        print("patrol.skip")
        m.done = true
        return
    end
    m.line = line
    if ai.me() == 1 then
        sites.put(dock, "b_dock", 0, 0)
        for i = 1, spec.defenders do
            sites.put(line, spec.escorts and spec.escorts[i] or spec.escort, 0, i-2)
        end
        if spec.fish > 0 then sites.put(line, spec.boat, 3, 0) end
        m.army, m.t = {}, {island=true}
    else
        for i = 1, spec.attackers do
            local kind = spec.raiders and spec.raiders[i] or spec.raid
            assert(ai.test_spawn(kind, line.x + 8*line.dx - (i-2)*line.dy, line.y + 8*line.dy + (i-2)*line.dx, 2))
        end
    end
    print(string.format("patrol.site side=%d x=%d y=%d dx=%d dy=%d dock_x=%d dock_y=%d",
        ai.me(), line.x, line.y, line.dx, line.dy, dock.x, dock.y))
end

local function escort(kind)
    if not spec.classes then return kind == spec.escort end
    for _, name in ipairs(spec.classes) do
        if name == kind then return true end
    end
end

-- The same opponent pursues the nearest escort, then the fishing boat.
local function attack(m, ids, now)
    if now < (m.next or 0) then return end
    m.next = now + 2000
    for _, id in ipairs(ids) do
        local u = ai.unit(id)
        local priority, target
        for _, foe in ipairs(ai.seen{enemy=true, near={u.x, u.y, 16}}) do
            local v = ai.unit(foe)
            if v and (escort(v.type) or v.type == spec.boat) then
                local score = (u.x-v.x)^2 + (u.y-v.y)^2 + (v.type == spec.boat and 400 or 0)
                if not priority or score < priority then priority, target = score, foe end
            end
        end
        if target then
            if u.action ~= "attack" or u.target ~= target then ai.attack({id}, target) end
        elseif u.action ~= "move" then
            ai.move({id}, m.line.x, m.line.y, {forced=true})
        end
    end
end

function M.step(view, m)
    if m.done then return {} end
    if not m.line then
        deploy(m)
        return {}
    end
    local now, me = view.time, ai.me()
    local ids = ai.units{type=spec.classes or (me == 1 and spec.escort or spec.raid)}
    local hp, boat = 0, 0
    for _, id in ipairs(ids) do hp = hp + math.max(0, ai.unit(id).hp) end
    if me == 1 then boat = #ai.units{type=spec.boat} end
    if not m.started then
        assert(#ids == (me == 1 and spec.defenders or spec.attackers), "deployment mismatch")
        for i, name in ipairs(spec.classes or {}) do
            local u = ai.class(name)
            print(string.format("patrol.stats side=%d kind=%d hp=%d attack=%d range=%d reload=%d sight=%d speed=%d",
                me, i, u.hp, u.attack, u.range, u.reload, u.sight, u.speed))
        end
        if me == 2 then ai.take(ids) else assert(boat == spec.fish, "missing fishing boat") end
        m.started = true
    end
    if hp ~= m.hp or boat ~= m.boat or now >= spec.finish then
        local mix = ""
        if spec.classes then
            for i, name in ipairs(spec.classes) do
                mix = mix .. string.format(" left%d=%d", i, #ai.units{type=name})
            end
        end
        print(string.format("patrol.row side=%d ms=%d hp=%d count=%d fish=%d%s", me, now, hp, #ids, boat, mix))
        m.hp, m.boat = hp, boat
    end
    if now >= spec.finish then
        m.done = true
        return {}
    end
    if me == 1 then
        -- Make the fishing boat an unreliable retreat destination.
        if spec.fish == 1 and not m.sailed and now >= 16000 then
            ai.move(ai.units{type=spec.boat}, m.line.x + 10*m.line.dx, m.line.y + 10*m.line.dy, {forced=true})
            m.sailed = true
        end
        sea.move(view, m)
    elseif #ids > 0 then
        attack(m, ids, now)
    end
    return {}
end

return M
