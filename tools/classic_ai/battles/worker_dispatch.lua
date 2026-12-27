-- Real movement and resource orders in the cleared battle arena.
local R = require("classic_lua.resource")
local D = require("classic_lua.dispatch")
local M = {}

function M.configure()
    return M
end

function M.init()
    ai.reflex{militia=false, danger=false}
end

function M.micro()
    ai.events()
end

local function check(ids, gold, stone, changed)
    local counts, jobs = ai.gatherers(true)
    local plain = ai.gatherers()
    for i, id in ipairs(ids) do
        if changed and i == 2 then
            assert(jobs[id] == stone.id, "transfer missing")
        elseif changed and i == 3 then
            assert(not jobs[id], "stopped worker still assigned")
        else
            assert(jobs[id] == gold.id, "worker vanished during approach")
        end
    end
    for i, site in ipairs({gold, stone}) do
        local n = (changed and ({4,1}) or {6,0})[i]
        assert((counts[site.id] or 0) == n and (plain[site.id] or 0) == n, "incorrect simulator count")
        assert(R.gatherers(site.id) == n, "incorrect Classic count")
    end
end

function M.step(view, m)
    ai.events()
    if ai.me() ~= 1 or m.done then return {} end
    R.begin_step(view)
    if not m.me then
        m.me, m.town_x, m.town_y = 1, 43, 58
        m.t = {personality={}, behavior={mining_limit=6}}
        m.cp = {era=view.era}
        R.state(m)
        assert(ai.test_spawn("res_stone_mine",58,82,0))
        assert(ai.test_spawn("res_gold_mine",72,63,0))
        assert(ai.test_spawn("b_settlement",75,63,1))
        assert(ai.test_spawn("b_settlement",61,82,1))
        for i=1,6 do assert(ai.test_spawn("citizen",45,53+i,1)) end
        return {}
    end
    D.observe(view, m, {})
    local gold = ai.unit(assert(ai.resources{kind="gold"}[1]))
    local stone = ai.unit(assert(ai.resources{kind="stone"}[1]))
    if not m.ordered then
        m.ids = ai.units{category="citizen"}
        assert(#m.ids == 6)
        m.ordered = view.time
        m.rm.centres = {{active=true,u={gold.id}}}
        ai.take(m.ids)
        for _, id in ipairs(m.ids) do assert(R.send_to_gather(m,id,gold)) end
    end
    check(m.ids, gold, stone, m.changed)
    if not m.changed then
        assert(not R.find_resource_target(view,m,"gold",nil,false), "full mine appeared to have room")
        local u = ai.unit(m.ids[1])
        if u.action == "move" and not u.target then
            m.approach = (m.approach or 0) + 1
            if m.approach == 8 then
                assert(R.send_to_gather(m,m.ids[1],gold))
                assert(R.send_to_gather(m,m.ids[2],stone))
                assert(R.send_crew(m,{m.ids[3]},ai.stop) == "ok")
                m.changed = view.time
                check(m.ids, gold, stone, true)
                assert(R.find_resource_target(view,m,"gold",nil,false).id == gold.id)
            end
        end
    elseif view.time >= m.changed + 7000 then
        m.done = true
        print("dispatch.workers travel=6 refresh=6 gold=4 stone=1 stopped=1")
    end
    return {}
end

return M
