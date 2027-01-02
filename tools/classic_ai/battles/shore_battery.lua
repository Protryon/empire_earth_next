-- A scout sees the tower, then disappears. Only the fixture knows
-- the two island sites. Both controllers receive the usual fog.
local G = require("landing_groups")
local S = require("island_site")
local M, spec, guns = {}, nil, nil
function M.configure(options)
    spec = options
    guns = require(spec.policy)
    return M
end
function M.init() ai.reflex{militia=false, danger=false} end
function M.micro() return {} end

local function deploy(m)
    local a, b = S.site(1,2), S.site(2,1)
    assert(a and b and a.sea == b.sea and a.home ~= b.home, "need two islands on the same sea")
    S.put(a, "b_dock", 0, 6)
    local offsets = {-2,2,-1,1}
    for i=1,4 do S.put(a, spec.ship, 1, offsets[i]) end
    S.put(b, "domestic_wolf", -1, 0)
    local x, y = b.x-spec.depth*b.dx, b.y-spec.depth*b.dy
    assert(ai.test_spawn(spec.tower, x, y, 2))
    for i=1,spec.crew do
        local d = offsets[i]
        assert(ai.test_spawn("female_citizen", x-b.dy*d, y+b.dx*d, 2))
    end
    m.b = b
end

local function observe(m)
    if not m.army then
        local gun
        for _, b in ipairs(ai.memory{buildings=true, enemy=true, armed=true}) do
            if b.type == spec.tower then gun = b break end
        end
        if not gun then return end
        local b = m.b
        m.army = {}
        m.group = G.create(m.army, {manual=true, role="army", task="attack"})
        m.group.crossing = {}
        m.L = {site_x=b.x, site_y=b.y, water_x=b.x+b.dx, water_y=b.y+b.dy, sea=b.sea,
            blocker={id=gun.id, type=gun.type, x=gun.x, y=gun.y, sea=b.sea}}
        m.known = gun.id
    end
    local repairing = {}
    for _, id in ipairs(ai.seen{enemy=true, category="citizen", near={m.L.blocker.x,m.L.blocker.y,5}}) do
        local u = ai.unit(id)
        if u and u.action == "repair" then
            assert(u.target == m.known and ai.unit(u.target), "hidden or wrong repair target")
            repairing[#repairing+1] = id
        elseif u then
            assert(not u.target, "hidden order disclosed")
        end
    end
    local ids = table.concat(repairing, ",")
    if m.seen ~= ids then
        print("salvo.watch ids=" .. ids)
        m.seen = ids
    end
    return true
end

local function bombard(view, m)
    if not observe(m) or view.time < spec.launch or view.time < (m.review or 0) then return end
    m.review = view.time + 3000
    if not m.sent then
        m.sent = true
        if spec.stale == 1 then
            assert(not ai.unit(m.known), "expected to lose sight before launch")
            -- Model an upgrade under fog retiring a remembered ID.
            m.L.blocker.id = -2
        end
        print(string.format("salvo.start tower=%d stale=%d", m.known, spec.stale))
    end
    if ai.unit(m.known) then m.L.blocker.id = m.known end
    local group = G.role(m.army, "shore_guns")
    if group then
        local live = {}
        for _, id in ipairs(group.units) do
            if ai.unit(id) then live[#live+1] = id end
        end
        group.units = live
    end
    if not guns.bombard(view, m, m.group, m.L) then m.stop = true end
end

local function repair(view, m, gun)
    local n, ready = 0, {}
    for _, id in ipairs(m.people) do
        local u = ai.unit(id)
        if u then
            n = n + 1
            if gun and u.target ~= gun.id then ready[#ready+1] = id end
        end
    end
    if n > 0 and gun and gun.hp*100 < 85*gun.hp_max and view.time >= (m.check or 0) then
        m.check = view.time + 4000
        if #ready > 0 then ai.repair(ready, gun.id) end
    end
    return n
end

function M.step(view, m)
    if m.done then return {} end
    local seat = ai.me()
    if seat == 1 and not m.b then deploy(m) return {} end
    local kind = seat == 1 and spec.ship or spec.tower
    local ids = ai.units{type=kind}
    local gun = seat == 2 and ai.unit(ids[1] or -2)
    if not m.started then
        if #ids == 0 then return {} end
        m.started = true
        if seat == 1 then
            assert(#ids == 4, "missing ships")
        else
            assert(#ids == 1, "extra battery")
            m.people = ai.units{type="female_citizen", near={gun.x,gun.y,5}}
            assert(#m.people == spec.crew, "wrong repair crew")
            if #m.people > 0 then ai.take(m.people) end
        end
        local levels = seat == 1 and spec.range or spec.guard
        for _=1,levels do assert(ai.improve(ids[1],11) == "ok", "range refused") end
    end
    local n = seat == 2 and repair(view,m,gun) or 0
    if seat == 1 and not m.stop then bombard(view,m) end
    local hp = 0
    for _, id in ipairs(ids) do hp = hp + math.max(0, ai.unit(id).hp) end
    if view.time >= spec.launch and not m.shown then
        m.shown = true
        print(string.format("salvo.stats seat=%d range=%d hp=%d", seat, ai.class(kind).range, hp))
    end
    if hp ~= m.hp or n ~= m.n or view.time >= spec.finish then
        print(string.format("salvo.row p=%d ms=%d hp=%d count=%d crew=%d", seat, view.time, hp, #ids, n))
        m.hp, m.n = hp, n
    end
    if view.time >= spec.finish then m.done = true end
    return {}
end
return M
