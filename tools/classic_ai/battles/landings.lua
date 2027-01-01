-- Controlled crossing on an unedited random map. The privileged
-- calls select the fixture, deploy it and check the result. The
-- planner sees only its own units and what the scout has explored.
local N = require("lib.navy")
local M, spec = {}, {}
function M.configure(settings) spec = settings return M end
function M.init() ai.reflex{militia=false, danger=false} end
function M.micro() return {} end

local function water(x, y)
    local t = ai.test_tile(x, y)
    return t and t.sea > 0 and t.sea
end

local function land(x, y)
    local t = ai.test_tile(x, y)
    if t and t.continent > 0 and t.terrain ~= 1 and t.terrain ~= 9 and t.terrain ~= 10 and t.terrain ~= 12 then
        return t.continent
    end
end

-- Find a strip of coast with room for the initial formation.
local function coast(x, y, dx, dy, width)
    local sea = water(x + dx, y + dy)
    if not sea then return end
    for i = -width, width do
        local u, v = x - i * dy, y + i * dx
        for j = 0, 6 do
            if not land(u - j * dx, v - j * dy) then return end
        end
        for j = 1, 3 do
            if water(u + j * dx, v + j * dy) ~= sea then return end
        end
    end
    return sea
end

local function site(player, width)
    local x, y = ai.test_town(player)
    if not x then return end
    local home = ai.test_tile(x, y).continent
    for sweep = 0, 30 do
        local offset = (sweep % 2 == 0 and -1 or 1) * ((sweep + 1) // 2)
        for _, dir in ipairs({{1,0},{-1,0},{0,1},{0,-1}}) do
            local dx, dy = dir[1], dir[2]
            for r = 5, 40 do
                local u, v = x - offset * dy + r * dx, y + offset * dx + r * dy
                if water(u, v) then
                    u, v = u - dx, v - dy
                    if r >= 13 and land(u, v) == home then
                        local sea = coast(u, v, dx, dy, width)
                        if sea then return {x=u, y=v, dx=dx, dy=dy, sea=sea, home=home} end
                    end
                    break
                end
            end
        end
    end
end

local function put(s, name, depth, across)
    local x, y = s.x + s.dx * depth - s.dy * across, s.y + s.dy * depth + s.dx * across
    assert(ai.test_spawn(name, x, y, 1), "could not deploy " .. name)
end

local function deploy(m)
    local a, b = site(1, 2), site(2, 1)
    if not a or not b or a.sea ~= b.sea or a.home == b.home then
        print("landing.skip no_pair")
        m.done = true
        return
    end
    put(a, "b_dock", 0, 6)
    for k = 1, spec.hulls do put(a, spec.transport, 2, k - 1) end
    put(b, "domestic_wolf", -3, 0)
    for i = 0, spec.n - 1 do put(a, spec.passenger, -2 - i // 5, i % 5 - 2) end
    m.a, m.b = a, b
end

local function start(m)
    local ids, ships = ai.units{type=spec.passenger}, N.transports("sea")
    assert(#ids == spec.n and #ships == spec.hulls, "incomplete deployment")
    if spec.method == "manifest" then
        local c = ai.class(spec.passenger)
        assert(c.transport_size and c.can_board_sea, "rebuild EE-SIM with transport class fields")
        local lift = N.manifest(ids, ships, "sea")
        assert(#lift.units == #ids and lift.missing == 0 and lift.excluded == 0)
        ships = lift.ships
    end
    local b = m.b
    local plan, reason = N.plan({x=b.x, y=b.y, player=2}, ids, ships, {site_x=b.x, site_y=b.y})
    assert(plan, reason)
    m.plan, m.ids, m.max = plan, ids, 0
end

function M.step(view, m)
    if ai.me() ~= 1 or m.done then return {} end
    if not m.a then deploy(m) return {} end
    if not m.plan then start(m) end
    local aboard, delivered, left, lost, other = 0, 0, 0, 0, 0
    for _, id in ipairs(m.ids) do
        local u = ai.unit(id)
        if not u or u.player ~= 1 then
            lost = lost + 1
        elseif u.inside then
            aboard = aboard + 1
        else
            local land_mass = ai.test_tile(u.x, u.y).continent
            if land_mass == m.b.home then delivered = delivered + 1
            elseif land_mass == m.a.home then left = left + 1
            else other = other + 1 end
        end
    end
    m.max = math.max(m.max, aboard)
    if delivered > 0 then m.first = m.first or view.time end
    if delivered > (m.high or 0) then m.high, m.last = delivered, view.time end
    local result, out = N.landing_step(m.plan)
    if result or view.time >= spec.deadline then
        local reported = result == "landed" and #out or 0
        print(string.format("landing.finish result=%s ms=%d peak=%d first=%d last=%d reported=%d delivered=%d left=%d other=%d aboard=%d lost=%d",
            result == "aborted" and out or result or "timeout", view.time, m.max, m.first or 0, m.last or 0,
            reported, delivered, left, other, aboard, lost))
        m.done = true
    end
    return {}
end
return M
