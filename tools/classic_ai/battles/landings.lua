-- Controlled crossing on an unedited random map. The privileged
-- calls select the fixture, deploy it and check the result. The
-- planner sees only its own units and what the scout has explored.
local N = require("lib.navy")
local M, spec = {}, {}
function M.configure(settings) spec = settings return M end
function M.init() ai.reflex{militia=false, danger=false} end
function M.micro() return {} end

local map = require("island_site")
local site, put = map.site, map.put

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
