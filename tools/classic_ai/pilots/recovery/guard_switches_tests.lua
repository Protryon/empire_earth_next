-- Give a defending group its previous target, then move a soldier into range.
package.path = "data/ai/?.lua;" .. package.path
local G = dofile(assert(arg[1]))
local function run(test, expected)
    local command
    local units = {
        [1]={id=1, player=1, category="soldier", type="guard", x=20, y=40,
             attack=test.attack or 10, range=test.range or 50, hp=100, action="attack", target=2},
        [2]={id=2, player=2, category=test.old or "citizen", type="old", x=20+(test.far or 6), y=40,
             attack=2, hp=50},
        [3]={id=3, player=2, category=test.kind or "soldier", type="near", x=20+(test.dx or 1), y=40+(test.dy or 0),
             attack=test.power or 12, hp=100},
    }
    ai = {
        time = function() return 10000 end,
        me = function() return 1 end,
        seen = function(q)
            if q.category then return {} end
            assert(q.enemy)
            return {2,3}
        end,
        unit = function(id) return units[id] end,
        get = function(ids) assert(#ids==0); return {} end,
        keys = function(t)
            local result = {}
            for k in pairs(t) do result[#result+1]=k end
            table.sort(result)
            return result
        end,
        can_hurt = function(a, b)
            assert(a=="guard" and b=="near")
            return not test.immune
        end,
        attack = function(ids, target)
            assert(#ids==1 and ids[1]==1 and not command)
            command=target
        end,
    }
    local mem = {}
    local g = G.create(mem, {task="defend", role=test.role or "army", x=20, y=40, radius=12})
    g.units = {1}
    g.aims[1] = 2
    g.air, g.sea = test.air, test.sea
    G.committed[1] = test.busy
    G.step({time=10000, town_x=20, town_y=40, claim_range=25}, mem, nil, not test.disabled)
    assert(g.aims[1]==expected, "expected aim " .. expected .. ", got " .. tostring(g.aims[1]))
    assert(command==(expected==3 and 3 or nil), "unexpected attack command")
end

run({},3)
run({role="pool",dy=1},3)
run({dx=2},2)
run({dx=4,range=400,far=7},3)
run({dx=4,range=399,far=7},2)
run({range=400,far=6},2)
run({far=2},2)
run({old="soldier"},2)
run({kind="citizen"},2)
run({power=0},2)
run({attack=0},2)
run({role="other"},2)
run({immune=true},2)
run({sea=true},2)
run({air=true},2)
run({disabled=true},2)
run({busy=true},2)
print("Checked the guard's previous aim, distance, weapon and orders")
