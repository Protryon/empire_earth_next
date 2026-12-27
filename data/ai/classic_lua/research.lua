-- Research queues and timing for this player.
local M = {}

function M.state(memory)
    local rs = memory.rs
    if rs == nil then
        rs = {ids = {}, candidates = {}, next_time = 0, epoch = -1, started = false, enabled = false}
        for e = 1, memory.t.epoch_count do
            rs.ids[e] = {}
        end
        memory.rs = rs
    end
    return rs
end

return M
