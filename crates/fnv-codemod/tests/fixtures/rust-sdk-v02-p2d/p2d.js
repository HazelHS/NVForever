let veh = null;

function onInit() {
    nvforever.eventsV02.subscribe("vehicle-impact");
    const mkWheel = (x, y, steerable, driven) => ({
        mount: { x, y, z: -20 },
        radius: 22,
        travel: 24,
        stiffness: 24000,
        damping: 3200,
        steerable,
        driven,
        maxSteerRad: 0.55,
        grip: 1.6,
    });
    nvforever.vehicles.defineVehicle({
        vehicleKey: "desert-buggy",
        name: "Mojave Buggy",
        asset: "assets/buggy.glb",
        driveKind: "wheeled",
        mass: 900,
        halfExtents: { x: 52, y: 96, z: 28 },
        comOffset: { x: 0, y: 0, z: -8 },
        wheels: [
            mkWheel(-46, 72, true, false),
            mkWheel(46, 72, true, false),
            mkWheel(-46, -68, false, true),
            mkWheel(46, -68, false, true),
        ],
        seats: [
            { role: "driver", localPos: { x: -16, y: -4, z: 18 }, exitOffset: { x: -96, y: 0, z: 24 } },
            { role: "passenger", localPos: { x: 16, y: -4, z: 18 }, exitOffset: { x: 96, y: 0, z: 24 } },
        ],
        trunkCapacity: 250,
    });
    veh = nvforever.vehicles.spawnVehicle("desert-buggy", { x: 100, y: 200, z: 50 }, { x: 0, y: 0, z: 0, w: 1 });
    nvforever.vehicles.setControls(veh, { throttle: 0.8, steer: -0.25, brake: 0, handbrake: false });
    nvforever.vehicles.applyForce(veh, { x: 0, y: 5000, z: 0 }, { x: 0, y: 0, z: 0 });
    nvforever.vehicles.applyTorque(veh, { x: 0, y: 0, z: 200 });
    nvforever.vehicles.setPartTransform(veh, "wheel_fl", { x: 0, y: 0, z: 2 }, { x: 0, y: 0, z: 0, w: 1 }, { x: 1, y: 1, z: 1 });
    nvforever.vehicles.mountActor(veh, 0, 0x14);
    nvforever.vehicles.openVehicleTrunk(veh);
    const st = nvforever.vehicles.getVehicleState(veh);
    if (st.rpm >= 0) {
        nvforever.log.info("state-ok");
    }
    nvforever.vehicles.dismountActor(veh, 0x14);
}

function onEventV02(kind, data) {
    if (kind === "vehicle-impact") {
        nvforever.log.info("impact:" + Math.floor(data.impulse));
        if (veh !== null) {
            nvforever.vehicles.setControls(veh, { throttle: 0, steer: 0, brake: 1, handbrake: true });
        }
    }
}
