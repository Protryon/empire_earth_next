-- Exercise the benchmark's decision adapter without loading a map or making a request.
local file = assert(io.open("tools/classic_ai/strategy/review.lua"))
local src = file:read("*a") .. "\nreturn review"
file:close()
local function run(choice, n, opts)
    opts = opts or {}
    local seen, ids = {}, {}
    for i = 1, n do ids[i] = i end
    local env = setmetatable({
        M = {PUSH = {min=20, max=48, town_r=30, tower_k=4}},
        d2 = function(x, y, a, b) return (x - a)^2 + (y - b)^2 end,
        print = function(line) seen[#seen + 1] = line end,
        foe_strength = function() return 0 end,
        G = {
            role = function(a, role) return a[role] end,
            create = function(a, data) a.created = data data.id = 9 return data end,
            add = function(a, g, take) g.units = take end,
        },
        ai = {
            keys = function(t) return t[1] and {1} or {} end,
            seen = function() return {471} end,
            get = function(list)
                if list[1] == 471 then return {category={opts.kind or "priest"}, x={21}, y={11}} end
                local hp, attack = {}, {}
                for i = 1, #list do hp[i], attack[i] = 100, 2 end
                return {hp=hp, attack=attack}
            end,
            memory = function() return opts.tower and {{type="b_tower", x=20, y=11}} or {} end,
            class = function() return {attack=5, range=800} end,
            reach = function() return not opts.blocked end,
        },
    }, {__index=_G})
    local code = src:gsub('local requested = "classic"', 'local requested = "' .. choice .. '"')
    local review = assert(load(code, "decision", "t", env))()
    local view = {time=61000, epoch=opts.epoch or 3, army_strength=n*200, army_count=n, citizens=101,
        stock={food=100, gold=50, stone=0, wood=10, iron=20}, town_x=1, town_y=1, threat_strength=opts.threat or 0,
        enemies={{player=3,epoch=2,seen_army=1,seen_strength=0,citizens_seen=0}}}
    local a = {hits=opts.hurt and {{t=opts.hurt}} or {}}
    local changed = review(view, a, view.enemies[1], 50, 30, ids, n * 200)
    local count = #seen
    assert(changed == (a.created ~= nil or a.next_push ~= nil))
    assert(not review(view, a, view.enemies[1], 50, 30, ids, n * 200))
    assert(#seen == count, "applied twice")
    return a, table.concat(seen, "\n")
end

local a, line = run("press", 96)
assert(#a.created.units == 48 and a.created.x == 50 and a.created.cover_max == 1)
assert(a.created.push_str == 9600 and line:find("press_strength=9600") and line:find("applied=press"))
a = run("press", 32)
assert(#a.created.units == 20)
a, line = run("press", 31)
assert(not a.created and line == "")
a, line = run("sweep", 32)
assert(#a.created.units == 10 and a.created.x == 21 and a.created.cover_max == 0 and line:find("applied=sweep"))
for _, opts in ipairs({{tower=true},{blocked=true},{kind="boat"},{kind="building"},
                        {threat=400},{hurt=31000}}) do
    a, line = run("sweep", 35, opts)
    assert(not a.created and line:find("applied=classic"))
end
a = run("press", 32, {hurt=30999})
assert(a.created)
a, line = run("reserve", 34)
assert(a.next_raid == 241000 and a.next_push == 241000 and line:find("applied=reserve"))
a, line = run("press", 35, {epoch=2})
assert(line == "" and not a.created)
a, line = run("classic", 35)
assert(not a.created and not a.next_raid and not a.next_push and line:find("applied=classic"))
print("Classic strategy decisions pass")
