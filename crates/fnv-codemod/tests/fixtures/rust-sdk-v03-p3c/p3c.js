const CRT_WGSL = `
fn mod_post(uv: vec2<f32>, scene: vec4<f32>, u: ModPostUniforms) -> vec4<f32> {
    let s = clamp(u.params[0].x, 0.0, 1.0);
    return vec4<f32>(mix(scene.rgb, scene.rgb * vec3<f32>(0.9, 1.1, 0.95), s), scene.a);
}
`;

function onInit() {
  const shader = nvforever.renderFx.registerPostShader({
    shaderKey: "crt_grade",
    wgslSource: CRT_WGSL,
    priority: 10,
    params: [0.65, 1.0],
  });
  nvforever.renderFx.updatePostShaderUniforms(shader, [0.8, 0.5], true);

  const cam = nvforever.renderFx.createRenderCamera({
    cameraKey: "drone_01",
    pos: { x: 100.0, y: 200.0, z: 300.0 },
    rot: { x: 0.0, y: 0.0, z: 0.0, w: 1.0 },
    fovDeg: 65.0,
    width: 256,
    height: 256,
    updateHz: 30.0,
  });
  nvforever.renderFx.updateRenderCamera(
    cam,
    { x: 110.0, y: 210.0, z: 310.0 },
    { x: 0.0, y: 0.0, z: 0.0, w: 1.0 },
    70.0,
    true
  );

  nvforever.renderFx.bindRenderCameraToHud(cam, {
    x: 0.72,
    y: 0.04,
    w: 0.24,
    h: 0.24,
    borderColor: { r: 0.2, g: 0.95, b: 0.45, a: 1.0 },
    borderWidth: 2.0,
    zOrder: 10,
    label: "CCTV-01",
  });

  const mesh = nvforever.vfx.spawnMeshInstance({
    asset: "procedural:box",
    transform: {
      translation: { x: 10.0, y: 20.0, z: 30.0 },
      rotation: { x: 0.0, y: 0.0, z: 0.0, w: 1.0 },
      scale: 1.0,
    },
    visible: true,
  });

  nvforever.renderFx.bindRenderCameraToMesh(cam, mesh, "Screen");

  nvforever.renderFx.setMaterialOverrideLayer("tmp_wet", {
    target: { kind: "global-wetness" },
    roughnessScale: 0.5,
    wetness: 0.75,
  });
  nvforever.renderFx.setMaterialOverrideLayer("holo_prop", {
    target: { kind: "mesh-handle", handle: mesh },
    roughnessScale: 0.3,
    metallicOverride: 0.2,
    emissiveColor: { r: 0.1, g: 0.9, b: 1.0, a: 1.0 },
    emissivePulseHz: 2.0,
    hologramDissolve: 0.5,
  });
  nvforever.renderFx.clearMaterialOverrideLayer("tmp_wet");

  const tmpShader = nvforever.renderFx.registerPostShader({
    shaderKey: "tmp_grade",
    wgslSource: CRT_WGSL,
    priority: 20,
    params: [0.2],
  });
  nvforever.renderFx.removePostShader(tmpShader);

  const tmpCam = nvforever.renderFx.createRenderCamera({
    cameraKey: "tmp_cam",
    pos: { x: 0.0, y: 0.0, z: 0.0 },
    rot: { x: 0.0, y: 0.0, z: 0.0, w: 1.0 },
    fovDeg: 60.0,
    width: 128,
    height: 128,
    updateHz: 15.0,
  });
  nvforever.renderFx.destroyRenderCamera(tmpCam);

  nvforever.log.info("p3c_init_ok");
}
