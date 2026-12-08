let veh = null;

function onInit() {
    nvforever.eventsV02.subscribe("vehicle-impact");
    nvforever.eventsV02.subscribe("vehicle-ai-arrived");
    nvforever.eventsV02.subscribe("vehicle-joint-broken");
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
    const trailer = nvforever.vehicles.spawnVehicle("desert-buggy", { x: 100, y: 0, z: 50 }, { x: 0, y: 0, z: 0, w: 1 });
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

    // Phase 2D.1: AI driving + hitch/winch joints.
    nvforever.vehicles.aiDriveTo(veh, {
        waypoints: [
            { x: 100, y: 500, z: 50 },
            { x: 300, y: 800, z: 50 },
        ],
        maxSpeed: 36,
        loopRoute: false,
        arrivalRadius: 90,
    });
    const joint = nvforever.vehicles.attachVehicleJoint({
        kind: "winch",
        vehicleA: veh,
        vehicleB: trailer,
        anchorA: { x: 0, y: -96, z: 0 },
        anchorB: { x: 0, y: 96, z: 0 },
        restLength: 140,
        breakForce: 45000,
        winchSpeed: 64,
    });
    let rejected = 0;
    try { nvforever.vehicles.setControls(joint, { throttle: 0.1 }); } catch (_) { rejected++; }
    try { nvforever.vehicles.setWinchLength(veh, 80); } catch (_) { rejected++; }
    try { nvforever.vehicles.detachVehicleJoint(veh); } catch (_) { rejected++; }
    if (rejected !== 3) throw new Error("expected 3 handle subkind rejections, got " + rejected);
    nvforever.vehicles.setWinchLength(joint, 80);
    nvforever.vehicles.detachVehicleJoint(joint);
    nvforever.vehicles.clearAiDrive(veh);
}

function onEventV02(kind, data) {
    if (kind === "vehicle-impact") {
        nvforever.log.info("impact:" + Math.floor(data.impulse));
        if (veh !== null) {
            nvforever.vehicles.setControls(veh, { throttle: 0, steer: 0, brake: 1, handbrake: true });
        }
    } else if (kind === "vehicle-ai-arrived") {
        if (data.completed && veh !== null) {
            nvforever.vehicles.clearAiDrive(veh);
        }
    } else if (kind === "vehicle-joint-broken") {
        if (veh !== null) {
            nvforever.vehicles.setControls(veh, { throttle: 0, steer: 0, brake: 0.5, handbrake: false });
        }
    }
}
