// SPDX-License-Identifier: MIT OR Apache-2.0
// API 0.2 Phase 2B QuickJS guest for 3-way parity tests (`Rust == Luau == QuickJS`).

const ids = {};
let tetherH = null;
let grabH = null;
let animH = null;

function catchCode(fn) {
  try {
    fn();
    return "ok";
  } catch (e) {
    return "err:" + (e && e.code ? e.code : "unknown");
  }
}

function layer(name) {
  return { name, priority: 10, weight: 1.0, mode: "override" };
}

function v3(x, y, z) {
  return { x, y, z };
}

function onInit() {
  ids.runAll = nvforever.script.registerFunction("P2b_RunAll", [], "text");
  ids.bad = nvforever.script.registerFunction("P2b_BadInputs", [], "text");
  ids.clear = nvforever.script.registerFunction("P2b_ClearAndReset", [], "text");
  ids.trap = nvforever.script.registerFunction("P2b_TrapAfterAlloc", [], "int");
  ids.perm = nvforever.script.registerFunction(
    "P2b_ProbePerm",
    [{ name: "which", kind: "text", optional: false }],
    "text",
  );
}

function onCall(id, args, _ctx) {
  if (id === ids.runAll) {
    const vel = nvforever.physics.getVelocity(0x14);
    nvforever.physics.setVelocity(0x14, v3(120.0, 0.0, 240.0));
    nvforever.physics.addImpulse(0x14, v3(0.0, 50.0, 100.0));
    nvforever.physics.setGravityScale(layer("low-grav"), 0x14, 0.5);
    nvforever.physics.setAirControl(layer("air-ctrl"), 2.0);
    nvforever.physics.setSpeedMultiplier(layer("sprint"), 0x14, 1.5);
    nvforever.physics.setFrictionScale(layer("ice"), 0x14, 0.2);
    nvforever.physics.setAirDrag(layer("glide"), 0x14, 0.4, 0.8);
    nvforever.physics.setTimeScale(layer("sandy"), 0.25, 0.9);

    const sweep = nvforever.physics.sweepCapsule(v3(0.0, 0.0, 64.0), v3(0.0, 200.0, 64.0), 16.0, 128.0);
    const ledge = nvforever.physics.findLedge(v3(0.0, 0.0, 0.0), v3(0.0, 1.0, 0.0), 120.0, 80.0);
    const ginfo = nvforever.physics.groundInfo(0x14);

    tetherH = nvforever.physics.attachTether(0x14, v3(100.0, 200.0, 600.0), 400.0, 60.0, 4.0, "pendulum");
    nvforever.physics.updateTether(tetherH, v3(110.0, 210.0, 620.0), 380.0);

    const radCount = nvforever.physics.applyRadialImpulse(v3(10.0, 20.0, 30.0), 500.0, 800.0, "quadratic", 200.0, true);
    nvforever.physics.setRagdoll(0x1234, true);

    grabH = nvforever.physics.grabRef(0x5678, v3(0.0, 100.0, 80.0), 50.0, 8.0);
    nvforever.physics.updateGrab(grabH, v3(10.0, 120.0, 90.0));

    nvforever.input.registerAction("grapple_swing", "KeyE");
    const pressed = nvforever.input.isPressed("grapple_swing");
    const jpress = nvforever.input.justPressed("grapple_swing");
    const jrel = nvforever.input.justReleased("grapple_swing");
    const ax = nvforever.input.axis("move-y");
    nvforever.input.consumeControl("jump");

    nvforever.camera.setLayer(layer("swing"), {
      fovOffset: 12.0,
      rollDeg: 8.0,
      localOffset: v3(0.0, -30.0, 10.0),
      lockPlayerMovement: false,
    });

    animH = nvforever.anim.play(0x14, "assets/anims/swing.kf", 1, 0.2, 1.0, true);
    nvforever.anim.attachPropToBone(0x14, "Bip01 R Hand", "procedural:box", {
      translation: v3(0.0, 2.0, 0.0),
      rotation: { x: 0.0, y: 0.0, z: 0.0, w: 1.0 },
      scale: 1.0,
    });

    const actors = nvforever.spatial.actorsInRadius(v3(0.0, 0.0, 0.0), 1000.0, 16);
    const refs = nvforever.spatial.refsInRadius(v3(0.0, 0.0, 0.0), 1000.0, ["WEAP"], 16);
    const path = nvforever.spatial.findNavmeshPath(v3(0.0, 0.0, 0.0), v3(100.0, 0.0, 0.0));
    const terrainZ = nvforever.spatial.sampleTerrainHeight(10.0, 20.0) ?? -1.0;
    const biome = nvforever.spatial.getBiome(v3(10.0, 20.0, 30.0)) ?? "";
    const ray = nvforever.spatial.raycast(v3(0.0, 0.0, 100.0), v3(0.0, 500.0, 400.0));

    nvforever.eventsV02.subscribe("jump");
    nvforever.eventsV02.subscribe("input-action");

    return `vel=${vel.x.toFixed(0)},${vel.y.toFixed(0)},${vel.z.toFixed(0)};sweep=${Boolean(sweep)};ledge=${Boolean(ledge)};ground=${ginfo.grounded};rad=${radCount};in=${pressed},${jpress},${jrel},${ax.toFixed(1)};sp=${actors.length},${refs.length},${path.length},${terrainZ.toFixed(0)},${biome},${Boolean(ray)}`;
  }
  if (id === ids.bad) {
    return [
      catchCode(() => nvforever.physics.setVelocity(0x14, v3(6000.0, 0.0, 0.0))),
      catchCode(() => nvforever.physics.setTimeScale(layer("t"), 0.01, 1.0)),
      catchCode(() => nvforever.physics.sweepCapsule(v3(0.0, 0.0, 0.0), v3(0.0, 100.0, 0.0), 600.0, 128.0)),
      catchCode(() => nvforever.physics.findLedge(v3(0.0, 0.0, 0.0), v3(0.0, 1.0, 0.0), 1500.0, 80.0)),
      catchCode(() => nvforever.camera.setLayer(layer("c"), { fovOffset: 90.0 })),
      catchCode(() => nvforever.anim.play(0x14, "../escape.kf", 0, 0.1, 1.0, false)),
      catchCode(() => nvforever.spatial.refsInRadius(v3(0.0, 0.0, 0.0), 100.0, ["TOOLONG"], 10)),
    ].join("|");
  }
  if (id === ids.clear) {
    const cleared = nvforever.camera.clearLayer("swing");
    nvforever.camera.setLayer(layer("swing"), { fovOffset: 6.0 });
    if (tetherH !== null) {
      nvforever.physics.detachTether(tetherH);
      tetherH = null;
    }
    if (grabH !== null) {
      nvforever.physics.releaseGrab(grabH, v3(0.0, 300.0, 100.0));
      grabH = null;
    }
    if (animH !== null) {
      nvforever.anim.stop(animH, 0.25);
      animH = null;
    }
    nvforever.eventsV02.unsubscribe("jump");
    return `cleared=${cleared}`;
  }
  if (id === ids.trap) {
    nvforever.physics.attachTether(0x14, v3(0.0, 0.0, 500.0), 300.0, 50.0, 4.0, "spring");
    nvforever.camera.setLayer(layer("trap-cam"), { rollDeg: 15.0 });
    while (true) {}
  }
  if (id === ids.perm) {
    const which = args[0];
    if (which === "physics") return catchCode(() => nvforever.physics.setVelocity(0x14, v3(1.0, 0.0, 0.0)));
    if (which === "input") return catchCode(() => nvforever.input.consumeControl("jump"));
    if (which === "anim") return catchCode(() => nvforever.anim.play(0x14, "assets/anims/a.kf", 0, 0.1, 1.0, false));
    if (which === "spatial") return catchCode(() => nvforever.spatial.actorsInRadius(v3(0.0, 0.0, 0.0), 100.0, 4));
    if (which === "events") return catchCode(() => nvforever.eventsV02.subscribe("jump"));
    return "unknown";
  }
  return null;
}

function onEventV02(kind, data) {
  let summary = "other";
  if (kind === "jump") {
    summary = `jump:${data.actor}:${data.feet.z.toFixed(0)}`;
  } else if (kind === "input-action") {
    summary = `input:${data.name}:${data.pressed}`;
  }
  nvforever.storage.set("event_v02", summary);
}

function onShutdown() {
  const guard = catchCode(() => nvforever.camera.setLayer(layer("shutdown-cam"), { fovOffset: 5.0 }));
  nvforever.storage.set("shutdown_guard", guard);
}
