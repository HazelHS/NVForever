function onInit() {
  nvforever.eventsV03.subscribe("portal-traversed");

  nvforever.worldBuilder.defineInteriorCell({
    cellKey: "bunker_01",
    name: "Vault Bunker",
    boundsMin: { x: -512, y: -512, z: -64 },
    boundsMax: { x: 512, y: 512, z: 384 },
    ambientColor: { r: 0.25, g: 0.35, b: 0.45, a: 1.0 },
    ambientIntensity: 1.2,
    fogColor: { r: 0.06, g: 0.09, b: 0.12, a: 1.0 },
    fogNear: 128,
    fogFar: 1024,
    ambientAudio: "assets/bunker_hum.ogg",
    defaultSpawn: { pos: { x: 0, y: 0, z: 4 }, yaw: 90 },
    shellAsset: "assets/bunker_room.glb",
    allowFastTravel: false,
  });

  nvforever.worldBuilder.registerDoorPortal({
    portalKey: "bunker_enter",
    srcCell: null,
    srcPos: { x: 100, y: 200, z: 10 },
    srcRadius: 96,
    srcRef: null,
    dstCell: "bunker_01",
    dstPos: { x: 0, y: 0, z: 4 },
    dstYaw: 90,
    promptText: "Enter Vault Bunker",
    visualAsset: "assets/bunker_hatch.glb",
  });

  nvforever.worldBuilder.registerDoorPortal({
    portalKey: "bunker_exit",
    srcCell: "bunker_01",
    srcPos: { x: 0, y: -120, z: 4 },
    srcRadius: 80,
    srcRef: null,
    dstCell: null,
    dstPos: { x: 100, y: 160, z: 10 },
    dstYaw: 0,
    promptText: "Exit to Mojave",
    visualAsset: null,
  });

  const nav = nvforever.worldBuilder.bakeNavmeshRegion({
    regionKey: "bunker_floor",
    cell: "bunker_01",
    boundsMin: { x: -256, y: -256, z: -16 },
    boundsMax: { x: 256, y: 256, z: 128 },
    surfaces: [
      {
        p0: { x: -200, y: -200, z: 0 },
        p1: { x: 200, y: -200, z: 0 },
        p2: { x: 200, y: 200, z: 0 },
        p3: { x: -200, y: 200, z: 0 },
      },
    ],
  });
  nvforever.worldBuilder.clearNavmeshRegion(nav);

  nvforever.worldBuilder.bakeNavmeshRegion({
    regionKey: "bunker_floor_v2",
    cell: "bunker_01",
    boundsMin: { x: -256, y: -256, z: -16 },
    boundsMax: { x: 256, y: 256, z: 128 },
    surfaces: [
      {
        p0: { x: -200, y: -200, z: 0 },
        p1: { x: 200, y: -200, z: 0 },
        p2: { x: 200, y: 200, z: 0 },
        p3: { x: -200, y: 200, z: 0 },
      },
    ],
  });

  nvforever.worldBuilder.setTerrainSculptLayer("pad", {
    brush: "flatten",
    center: { x: 100, y: 200, z: 10 },
    radius: 256,
    deltaHeight: 0,
    falloff: 0.4,
    splatColor: { r: 0.52, g: 0.53, b: 0.50, a: 1.0 },
  });

  nvforever.worldBuilder.setTerrainSculptLayer("tmp_mound", {
    brush: "raise",
    center: { x: 300, y: 200, z: 10 },
    radius: 128,
    deltaHeight: 32,
    falloff: 0.5,
    splatColor: null,
  });
  nvforever.worldBuilder.clearTerrainSculptLayer("tmp_mound");

  nvforever.worldBuilder.teleportToInterior("bunker_01", null, null);
  nvforever.worldBuilder.exitInterior();
}

function onEventV03(ev) {
  if (ev.kind === "portal-traversed") {
    const dst = ev.dstCell || "exterior";
    nvforever.log.info(`ev3:portal:actor=${ev.actor}:dst=${dst}`);
  }
}
