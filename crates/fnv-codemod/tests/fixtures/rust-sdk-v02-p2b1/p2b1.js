function onInit() {
    const sp = nvf.hudOverlay.worldToScreen({ x: 100.0, y: 200.0, z: 50.0 });
    if (!sp || !sp.onScreen) throw new Error("worldToScreen expected onScreen");

    const rect = nvf.hudOverlay.drawRect({
        x: 0.05, y: 0.05, w: 0.25, h: 0.12,
        fill: { r: 0.05, g: 0.08, b: 0.12, a: 0.8 },
        borderWidth: 2.0,
        borderColor: { r: 1.0, g: 0.78, b: 0.2, a: 1.0 },
        zOrder: 1,
    });
    nvf.hudOverlay.updateRect(rect, {
        x: 0.05, y: 0.05, w: 0.28, h: 0.12,
        fill: { r: 0.05, g: 0.08, b: 0.12, a: 0.85 },
        borderWidth: 2.0,
        borderColor: { r: 1.0, g: 0.78, b: 0.2, a: 1.0 },
        zOrder: 1,
    });

    const bar = nvf.hudOverlay.drawBar({
        x: 0.06, y: 0.11, w: 0.22, h: 0.03,
        value: 0.75,
        fill: { r: 0.2, g: 0.9, b: 0.4, a: 1.0 },
        bg: { r: 0.1, g: 0.1, b: 0.1, a: 0.8 },
        borderColor: { r: 1.0, g: 0.85, b: 0.3, a: 1.0 },
        label: "SHIELD 75%",
        zOrder: 2,
    });
    nvf.hudOverlay.updateBar(bar, {
        x: 0.06, y: 0.11, w: 0.22, h: 0.03,
        value: 0.85,
        fill: { r: 0.2, g: 0.9, b: 0.4, a: 1.0 },
        bg: { r: 0.1, g: 0.1, b: 0.1, a: 0.8 },
        borderColor: { r: 1.0, g: 0.85, b: 0.3, a: 1.0 },
        label: "SHIELD 85%",
        zOrder: 2,
    });

    const text = nvf.hudOverlay.drawText({
        x: 0.06, y: 0.06,
        text: "PARRY ACTIVE",
        fontSize: 20.0,
        color: { r: 1.0, g: 0.9, b: 0.5, a: 1.0 },
        align: "left",
        shadow: true,
        zOrder: 3,
        ttlSecs: 30.0,
    });
    nvf.hudOverlay.updateText(text, {
        x: 0.06, y: 0.06,
        text: "PARRY READY",
        fontSize: 20.0,
        color: { r: 1.0, g: 0.9, b: 0.5, a: 1.0 },
        align: "left",
        shadow: true,
        zOrder: 3,
        ttlSecs: 30.0,
    });

    nvf.hudOverlay.drawIcon({
        asset: "assets/emblem.png",
        x: 0.27, y: 0.06, w: 0.04, h: 0.06,
        tint: { r: 1.0, g: 1.0, b: 1.0, a: 1.0 },
        zOrder: 4,
    });

    const radial = nvf.hudOverlay.drawRadialMenu({
        centerX: 0.5, centerY: 0.5,
        innerRadius: 0.06, outerRadius: 0.20,
        entries: [
            { id: "parry", label: "Parry Stance", color: { r: 0.15, g: 0.35, b: 0.55, a: 0.85 } },
            { id: "plasma", label: "Arc Bolt", color: { r: 0.55, g: 0.25, b: 0.15, a: 0.85 } },
        ],
        zOrder: 10,
    });

    nvf.eventsV02.subscribe("radial-select");
    nvf.combat.onPreDamage((ev) => {
        if (ev.isHeadshot) {
            return { scale: 1.0, flatDelta: 0.0, cancel: true, reflectToAttacker: 12.0 };
        }
        return { scale: 0.5, flatDelta: -5.0, cancel: false, reflectToAttacker: 10.0 };
    });

    nvf.combat.spawnProjectile({
        visual: "procedural:sphere",
        origin: { x: 0.0, y: 120.0, z: 80.0 },
        direction: { x: 0.0, y: 1.0, z: 0.2 },
        speed: 600.0,
        gravityScale: 0.5,
        homingTurnRate: 0.0,
        maxBounces: 2,
        damage: 40.0,
        shooter: 0x14,
        impactRadius: 120.0,
        impactColor: { r: 0.2, g: 0.9, b: 1.0, a: 1.0 },
        lifetimeSecs: 6.0,
    });

    nvf.modScope.releaseHandle(radial);
}

function onEventV02(kind, data) {
    if (kind === "radial-select") {
        nvf.log.info(`radial:${data.handle}:${data.entryId}`);
    }
}
