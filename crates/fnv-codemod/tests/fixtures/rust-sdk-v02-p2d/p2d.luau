local veh = nil

function on_init()
    events_v02.subscribe("vehicle-impact")
    local function mk_wheel(x, y, steerable, driven)
        return {
            mount = { x = x, y = y, z = -20 },
            radius = 22,
            travel = 24,
            stiffness = 24000,
            damping = 3200,
            steerable = steerable,
            driven = driven,
            max_steer_rad = 0.55,
            grip = 1.6,
        }
    end
    assert(vehicles.define_vehicle({
        vehicle_key = "desert-buggy",
        name = "Mojave Buggy",
        asset = "assets/buggy.glb",
        drive_kind = "wheeled",
        mass = 900,
        half_extents = { x = 52, y = 96, z = 28 },
        com_offset = { x = 0, y = 0, z = -8 },
        wheels = {
            mk_wheel(-46, 72, true, false),
            mk_wheel(46, 72, true, false),
            mk_wheel(-46, -68, false, true),
            mk_wheel(46, -68, false, true),
        },
        seats = {
            { role = "driver", local_pos = { x = -16, y = -4, z = 18 }, exit_offset = { x = -96, y = 0, z = 24 } },
            { role = "passenger", local_pos = { x = 16, y = -4, z = 18 }, exit_offset = { x = 96, y = 0, z = 24 } },
        },
        trunk_capacity = 250,
    }))
    veh = assert(vehicles.spawn_vehicle("desert-buggy", { x = 100, y = 200, z = 50 }, { x = 0, y = 0, z = 0, w = 1 }))
    assert(vehicles.set_controls(veh, { throttle = 0.8, steer = -0.25, brake = 0, handbrake = false }))
    assert(vehicles.apply_force(veh, { x = 0, y = 5000, z = 0 }, { x = 0, y = 0, z = 0 }))
    assert(vehicles.apply_torque(veh, { x = 0, y = 0, z = 200 }))
    assert(vehicles.set_part_transform(veh, "wheel_fl", { x = 0, y = 0, z = 2 }, { x = 0, y = 0, z = 0, w = 1 }, { x = 1, y = 1, z = 1 }))
    assert(vehicles.mount_actor(veh, 0, 0x14))
    assert(vehicles.open_vehicle_trunk(veh))
    local st = assert(vehicles.get_vehicle_state(veh))
    if st.rpm >= 0 then
        log.info("state-ok")
    end
    assert(vehicles.dismount_actor(veh, 0x14))
end

function on_event_v02(kind, data)
    if kind == "vehicle-impact" then
        log.info("impact:" .. tostring(math.floor(data.impulse)))
        if veh ~= nil then
            vehicles.set_controls(veh, { throttle = 0, steer = 0, brake = 1, handbrake = true })
        end
    end
end
