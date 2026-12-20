-- Reveal the test patch by walking the builders to it. Use the same
-- workers to found a Granary on either the anchor or Classic's choice.
local R = require("classic_lua.resource")
local B = require("classic_lua.build")
local M = {}
local x, y, choose = ANCHOR
local class = "b_granary"

function M.init()
    ai.reflex{militia=false, danger=false}
end

function M.step(view, memory)
    local ids = ai.units{category="citizen"}
    if not memory.started then
        memory.started = true
        assert(view.epoch == 2)
        if #ids < 8 then
            assert(ai.train(ai.units{type="b_capitol"}[1], "citizen", 8 - #ids) == "ok")
        end
        ai.move(ids, x + 3, y + 1)
    end
    if not memory.walked and #ids >= 8 then
        ai.move(ids, x + 4, y + 1)
        memory.walked = true
    end
    if not memory.placed and view.time >= 160000 then
        assert(memory.walked and ai.tile(x, y).explored)
        local ax, ay = x, y
        if choose then
            R.begin_step(view)
            memory.t = {personality={claim_range=true}}
            ax, ay = B.find_site(view, memory, class)
            assert(ax, "no reachable Granary site")
        end
        local _, _, n = ai.find_site(class, ax, ay, {min=0, max=0, farms=true})
        assert(n, "no field preview at chosen location")
        print(string.format("fields.probe x=%d y=%d plots=%d", ax, ay, n))
        assert(ai.build(ids, class, ax, ay) == "ok")
        memory.placed = true
    end
    return {}
end

function M.micro() return {} end
return M
