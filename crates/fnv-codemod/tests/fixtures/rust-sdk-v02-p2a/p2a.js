// SPDX-License-Identifier: MIT OR Apache-2.0
// JavaScript twin of rust-sdk-v02-p2a fixture.
let runAllId, badId, clearId, trapId, permId;
let lightH, soundH;

function errCode(fn) {
    try {
        fn();
        return "ok";
    } catch (e) {
        return "err:" + e.code;
    }
}

function stormSpec(name) {
    return { name, priority: 10, weight: 0.75, mode: "override" };
}

function sampleLight(intensity) {
    return {
        kind: "point",
        position: { x: 10, y: 20, z: 30 },
        color: { r: 1.0, g: 0.8, b: 0.4 },
        intensity,
        radius: 512.0,
        innerAngle: 0.0,
        outerAngle: 0.6,
        castsShadows: false,
        flickerAmplitude: 0.1,
        flickerHz: 4.0,
    };
}

function sampleBoneLight(intensity) {
    const l = sampleLight(intensity);
    delete l.position;
    l.anchor = { actor: 0x14, bone: "Weapon", localOffset: { x: 0, y: 0, z: 8 } };
    return l;
}

function sampleBeam(segments) {
    return {
        start: { x: 0, y: 0, z: 10 },
        end: { x: 100, y: 0, z: 10 },
        width: 2.0,
        color: { r: 0.4, g: 0.9, b: 1.0 },
        alpha: 0.9,
        sag: 4.0,
        segments,
        emissive: true,
    };
}

function sampleParticles(burstCount) {
    return {
        position: { x: 1, y: 2, z: 3 },
        velocity: { x: 0, y: 0, z: 16 },
        spreadAngle: 0.5,
        rate: 12.0,
        lifetime: 1.5,
        sizeStart: 4.0,
        sizeEnd: 1.0,
        colorStart: { r: 0.9, g: 0.7, b: 0.3 },
        colorEnd: { r: 0.4, g: 0.3, b: 0.2 },
        alpha: 0.8,
        gravity: -20.0,
        burstCount,
    };
}

function sampleBoneAdditiveParticles() {
    const p = sampleParticles(0);
    delete p.position;
    p.anchor = { actor: 0x14, bone: "Weapon", localOffset: { x: 0, y: 0, z: 4 } };
    p.rate = 24.0;
    p.additive = true;
    p.emitRadius = 12.0;
    return p;
}

function onInit() {
    runAllId = nvforever.script.registerFunction("P2a_RunAll", [], "text");
    badId = nvforever.script.registerFunction("P2a_BadInputs", [], "text");
    clearId = nvforever.script.registerFunction("P2a_Clear", [], "text");
    trapId = nvforever.script.registerFunction("P2a_TrapAfterAlloc", [], "int");
    permId = nvforever.script.registerFunction(
        "P2a_ProbePerm",
        [{ name: "which", kind: "text" }],
        "text",
    );
}

function onCall(id, args, _ctx) {
    if (id === runAllId) {
        nvforever.weather.setLayer(stormSpec("dust"), {
            fogStart: 250.0,
            fogEnd: 2500.0,
            fogColor: { r: 0.8, g: 0.55, b: 0.3 },
            windVector: { x: 120.0, y: -40.0, z: 0.0 },
            precipitation: {
                kind: "sandstorm",
                density: 0.8,
                speed: 1.4,
                tint: { r: 0.85, g: 0.65, b: 0.4 },
            },
        });
        const st = nvforever.weather.getState();
        nvforever.weather.triggerLightning(
            { x: 50, y: 60, z: 400 },
            1.5,
            { r: 0.7, g: 1.0, b: 0.8 },
        );

        nvforever.vfx.drawBeam(sampleBeam(4));
        const rope = nvforever.vfx.setRope(null, sampleBeam(6));
        const rope2 = nvforever.vfx.setRope(rope, sampleBeam(8));
        if (nvforever.modScope.token(rope2) !== nvforever.modScope.token(rope)) {
            throw new Error("rope token changed");
        }
        lightH = nvforever.vfx.spawnDynamicLight(sampleLight(2500.0));
        nvforever.vfx.updateLight(lightH, sampleBoneLight(3200.0));
        const emitter = nvforever.vfx.spawnParticleEmitter(sampleParticles(0));
        nvforever.vfx.updateParticleEmitter(emitter, sampleBoneAdditiveParticles());
        nvforever.vfx.burstParticles(sampleParticles(16));
        nvforever.vfx.spawnDecal({
            position: { x: 0, y: 0, z: 0 },
            normal: { x: 0, y: 0, z: 1 },
            size: 16.0,
            rotation: 0.25,
            color: { r: 0.2, g: 0.8, b: 0.3 },
            alpha: 0.75,
            texture: "assets/textures/scorch.dds",
            lifetimeSecs: 12.0,
        });
        nvforever.vfx.setPostProcessLayer(stormSpec("dust-grade"), {
            vignetteIntensity: 0.35,
            chromaticAberration: 0.15,
            saturation: 0.85,
        });
        const mesh = nvforever.vfx.spawnMeshInstance({
            asset: "assets/meshes/beacon.glb",
            transform: { translation: { x: 5, y: 6, z: 7 }, scale: 1.0 },
            tint: { r: 0.6, g: 0.9, b: 0.6 },
            visible: true,
        });
        nvforever.vfx.updateMeshInstance(
            mesh,
            { translation: { x: 8, y: 9, z: 10 }, scale: 1.0 },
            false,
        );

        soundH = nvforever.audio.playSound2d("assets/audio/rad_thunder.wav", 0.9, 1.0);
        nvforever.audio.updateSound(soundH, 0.75, 1.35, { x: 12, y: 24, z: 36 });
        nvforever.audio.playSound3d(0x1234, { x: 10, y: 20, z: 30 }, 0.8, 1.0, 64.0, 1024.0);
        nvforever.audio.attachSoundToRef(
            "assets/audio/dust_wind.wav",
            0x14,
            0.6,
            1.0,
            32.0,
            512.0,
            true,
        );
        nvforever.audio.setMusicLayer({
            name: "storm-bed",
            source: "assets/audio/dust_wind.wav",
            priority: 5,
            fadeSecs: 2.0,
            loopAudio: true,
            volume: 0.7,
        });

        const wxStr =
            st.currentWeatherId !== undefined ? `Some(${st.currentWeatherId})` : "None";
        return `ok:wx=${wxStr}:prec=${st.effectivePrecipitation}:r=${nvforever.modScope.token(rope)}:l=${nvforever.modScope.token(lightH)}:s=${nvforever.modScope.token(soundH)}`;
    } else if (id === badId) {
        const ePath = errCode(() => nvforever.audio.playSound2d("assets/../escape.wav", 1.0, 1.0));
        const eNan = errCode(() =>
            nvforever.weather.triggerLightning(
                { x: NaN, y: 0, z: 0 },
                1.0,
                { r: 1, g: 1, b: 1 },
            ),
        );
        const eSeg = errCode(() => nvforever.vfx.drawBeam(sampleBeam(0)));
        const eKind = errCode(() => nvforever.audio.stopSound(lightH));
        const eGlb = errCode(() =>
            nvforever.vfx.spawnMeshInstance({
                asset: "assets/../escape.glb",
                transform: { translation: { x: 0, y: 0, z: 0 }, scale: 1.0 },
                visible: true,
            }),
        );
        const badP = sampleParticles(0);
        badP.emitRadius = -5.0;
        const eRad = errCode(() => nvforever.vfx.spawnParticleEmitter(badP));
        return `${ePath}|${eNan}|${eSeg}|${eKind}|${eGlb}|${eRad}`;
    } else if (id === clearId) {
        const w1 = nvforever.weather.clearLayer("dust");
        const w2 = nvforever.weather.clearLayer("dust");
        const p1 = nvforever.vfx.clearPostProcessLayer("dust-grade");
        const m1 = nvforever.audio.clearMusicLayer("storm-bed");
        nvforever.audio.stopSound(soundH);
        const sStop = errCode(() => nvforever.audio.stopSound(soundH));
        return `${w1}:${w2}:${p1}:${m1}:${sStop}`;
    } else if (id === trapId) {
        nvforever.weather.setLayer(stormSpec("transient-trap"), { fogDensity: 0.9 });
        nvforever.vfx.spawnDynamicLight(sampleLight(1000.0));
        nvforever.audio.playSound2d("assets/audio/rad_thunder.wav", 1.0, 1.0);
        while (true) {}
    } else if (id === permId) {
        const which = args[0];
        if (which === "weather") {
            return errCode(() => nvforever.weather.getState());
        } else if (which === "vfx") {
            return errCode(() => nvforever.vfx.drawBeam(sampleBeam(2)));
        } else if (which === "audio") {
            return errCode(() =>
                nvforever.audio.playSound2d("assets/audio/rad_thunder.wav", 1.0, 1.0),
            );
        }
    }
    throw new Error("unknown function");
}

function onShutdown() {
    const w = errCode(() => nvforever.weather.setLayer(stormSpec("during-shutdown"), {}));
    const l = errCode(() => nvforever.vfx.spawnDynamicLight(sampleLight(500.0)));
    try {
        nvforever.storage.set("shutdown_guard", `${w}|${l}`);
    } catch (_) {}
}
