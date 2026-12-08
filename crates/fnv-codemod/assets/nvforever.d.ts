// NVForever Code Mods JavaScript / TypeScript API Declarations (API 0.1 + API 0.2)

declare namespace NVForever {
  export type FormId = number;
  export type ScriptValue = null | undefined | number | string | { readonly form: FormId };

  export type ParamKind =
    | "int"
    | "number"
    | "form"
    | "ref"
    | "text"
    | "actor-value"
    | "any";

  export interface ScriptParam {
    name: string;
    kind: ParamKind;
    optional?: boolean;
  }

  export interface CallContext {
    readonly callingRef?: FormId;
    readonly selfRef?: FormId;
    readonly unit: string;
  }

  export type EventKind =
    | "game-loaded"
    | "new-game"
    | "before-save"
    | "cell-attached"
    | "cell-detached"
    | "load-3d"
    | "unload-3d"
    | "equip"
    | "unequip"
    | "item-added"
    | "item-removed"
    | "hit"
    | "death"
    | "activate"
    | "combat-start"
    | "combat-end"
    | "quest-stage"
    | "menu-open"
    | "menu-close"
    | "message-box-answer"
    | "tick";

  export type HookKind =
    | "damage"
    | "hit-chance"
    | "barter-price"
    | "xp-reward"
    | "loot-roll"
    | "fall-damage";

  export interface InventoryStack {
    readonly item: FormId;
    readonly count: number;
  }

  export type ErrorCode =
    | "not-found"
    | "wrong-type"
    | "not-loaded"
    | "invalid-arg"
    | "denied"
    | "wrong-stage"
    | "failed";

  export interface HostError extends Error {
    readonly code: ErrorCode;
    readonly message: string;
  }

  export type HandleKind =
    | "light"
    | "beam"
    | "rope"
    | "particle-emitter"
    | "decal"
    | "mesh-instance"
    | "sound"
    | "input-binding"
    | "tether"
    | "runtime-form"
    | "world-reference"
    | "leveled-list-injection"
    | "animation"
    | "attached-prop"
    | "ai-order"
    | "encounter-spawner"
    | "dialogue-tree"
    | "vehicle"
    | "vehicle-joint";

  export interface OwnedHandle {
    readonly __brand: "nvforever.OwnedHandle";
  }

  export type BlendMode = "add" | "multiply" | "override";

  export interface LayerSpec {
    name: string;
    priority?: number;
    weight?: number;
    mode?: BlendMode;
  }

  export interface Rgb {
    r: number;
    g: number;
    b: number;
  }

  export interface Vec3 {
    x: number;
    y: number;
    z: number;
  }

  export interface Quat {
    x: number;
    y: number;
    z: number;
    w: number;
  }

  export interface Transform {
    translation: Vec3;
    rotation?: Quat;
    scale?: number;
  }

  export type PrecipitationKind =
    | "none"
    | "rain"
    | "snow"
    | "ash"
    | "sandstorm"
    | "rad-storm";

  export interface PrecipitationSpec {
    kind: PrecipitationKind;
    density?: number;
    speed?: number;
    tint?: Rgb;
  }

  export interface WeatherLayerPatch {
    skyZenith?: Rgb;
    skyHorizon?: Rgb;
    skyLower?: Rgb;
    sunColor?: Rgb;
    sunDirection?: Vec3;
    ambientColor?: Rgb;
    ambientIntensity?: number;
    directionalColor?: Rgb;
    directionalIntensity?: number;
    rtgiTint?: Rgb;
    rtgiBounceMultiplier?: number;
    fogStart?: number;
    fogEnd?: number;
    fogDensity?: number;
    fogColor?: Rgb;
    cloudSpeed?: number;
    cloudCoverage?: number;
    cloudOpacity?: number;
    cloudTint?: Rgb;
    windVector?: Vec3;
    windTurbulence?: number;
    precipitation?: PrecipitationSpec;
  }

  export interface WeatherState {
    readonly currentWeatherId?: FormId;
    readonly outgoingWeatherId?: FormId;
    readonly transition: number;
    readonly effectiveWind: Vec3;
    readonly effectiveFogStart: number;
    readonly effectiveFogEnd: number;
    readonly effectiveFogDensity: number;
    readonly effectiveCloudCoverage: number;
    readonly effectivePrecipitation: PrecipitationKind;
    readonly isInterior: boolean;
    readonly isUnderwater: boolean;
  }

  export type BeamAnchor = Vec3 | { world: Vec3 } | { actor: FormId; bone: string };
  export type VfxAnchor =
    | Vec3
    | { world: Vec3 }
    | { actor: FormId; bone: string; localOffset?: Vec3 };

  export interface BeamSpec {
    start: BeamAnchor;
    end: BeamAnchor;
    width: number;
    color?: Rgb;
    alpha?: number;
    sag?: number;
    segments?: number;
    emissive?: boolean;
  }

  export type LightKind = "point" | "spot";

  export interface LightSpec {
    kind?: LightKind;
    anchor?: VfxAnchor;
    position?: Vec3;
    direction?: Vec3;
    color?: Rgb;
    intensity: number;
    radius: number;
    innerAngle?: number;
    outerAngle?: number;
    castsShadows?: boolean;
    flickerAmplitude?: number;
    flickerHz?: number;
  }

  export interface ParticleEmitterSpec {
    anchor?: VfxAnchor;
    position?: Vec3;
    velocity?: Vec3;
    spreadAngle?: number;
    rate?: number;
    lifetime: number;
    sizeStart?: number;
    sizeEnd?: number;
    colorStart?: Rgb;
    colorEnd?: Rgb;
    alpha?: number;
    gravity?: number;
    texture?: string;
    burstCount?: number;
    additive?: boolean;
    emitRadius?: number;
  }

  export interface DecalSpec {
    position: Vec3;
    normal: Vec3;
    size: number;
    rotation?: number;
    color?: Rgb;
    alpha?: number;
    texture: string;
    lifetimeSecs?: number;
  }

  export interface PostProcessPatch {
    vignetteIntensity?: number;
    chromaticAberration?: number;
    radialBlurIntensity?: number;
    gradeTint?: Rgb;
    saturation?: number;
    contrast?: number;
    nightVisionIntensity?: number;
  }

  export interface MeshInstanceSpec {
    asset: string;
    transform: Transform;
    tint?: Rgb;
    visible?: boolean;
  }

  export type SoundSource = string | FormId | { asset: string } | { form: FormId };

  export interface MusicLayerSpec {
    name: string;
    source: SoundSource;
    priority?: number;
    fadeSecs?: number;
    loopAudio?: boolean;
    volume?: number;
  }

  export interface ModScope {
    /** Clear caller-owned layers with the given name. Throws HostError on host failure. */
    clearLayer(name: string): boolean;
    /** Release a caller-owned handle. Throws HostError on host failure. */
    releaseHandle(handle: OwnedHandle): void;
    /** Wrap a positive integer token and handle kind into an opaque OwnedHandle. */
    handle(token: number, kind: HandleKind): OwnedHandle;
    /** Read the numeric token of an OwnedHandle. */
    token(handle: OwnedHandle): number;
    /** Read the handle kind name of an OwnedHandle. */
    kind(handle: OwnedHandle): HandleKind;
  }

  export interface WeatherApi {
    setLayer(spec: LayerSpec, patch: WeatherLayerPatch): void;
    clearLayer(name: string): boolean;
    getState(): WeatherState;
    triggerLightning(pos: Vec3, intensity: number, color: Rgb): void;
  }

  export interface VfxApi {
    drawBeam(spec: BeamSpec): void;
    setRope(handle: OwnedHandle | null | undefined, spec: BeamSpec): OwnedHandle;
    spawnDynamicLight(spec: LightSpec): OwnedHandle;
    updateLight(handle: OwnedHandle, spec: LightSpec): void;
    spawnParticleEmitter(spec: ParticleEmitterSpec): OwnedHandle;
    updateParticleEmitter(handle: OwnedHandle, spec: ParticleEmitterSpec): void;
    burstParticles(spec: ParticleEmitterSpec): void;
    spawnDecal(spec: DecalSpec): OwnedHandle;
    setPostProcessLayer(spec: LayerSpec, patch: PostProcessPatch): void;
    clearPostProcessLayer(name: string): boolean;
    spawnMeshInstance(spec: MeshInstanceSpec): OwnedHandle;
    updateMeshInstance(handle: OwnedHandle, transform: Transform, visible: boolean): void;
  }

  export interface AudioApi {
    playSound2d(source: SoundSource, volume?: number, pitch?: number): OwnedHandle;
    playSound3d(
      source: SoundSource,
      pos: Vec3,
      volume: number,
      pitch: number,
      minDist: number,
      maxDist: number,
    ): OwnedHandle;
    attachSoundToRef(
      source: SoundSource,
      target: FormId,
      volume: number,
      pitch: number,
      minDist: number,
      maxDist: number,
      loopAudio: boolean,
    ): OwnedHandle;
    updateSound(handle: OwnedHandle, volume: number, pitch: number, pos?: Vec3 | null): void;
    setMusicLayer(spec: MusicLayerSpec): void;
    clearMusicLayer(name: string): boolean;
    stopSound(handle: OwnedHandle): void;
  }

  export type SwingMode = "spring" | "pendulum";
  export type FalloffMode = "linear" | "quadratic";
  export type AxisKind = "move-x" | "move-y" | "look-x" | "look-y";
  export type EventKindV02 =
    | "weapon-fire"
    | "projectile-hit"
    | "jump"
    | "reload"
    | "footstep"
    | "craft"
    | "lockpick"
    | "hack"
    | "crosshair-target"
    | "weather-tick"
    | "movement-tick"
    | "input-action"
    | "radial-select"
    | "custom-activate"
    | "terminal-choice"
    | "effect-tick"
    | "effect-end"
    | "vehicle-impact"
    | "vehicle-ai-arrived"
    | "vehicle-joint-broken";

  export interface SweepHit {
    readonly point: Vec3;
    readonly normal: Vec3;
    readonly distance: number;
    readonly hitRef?: FormId;
    readonly material?: string;
  }

  export interface LedgeHit {
    readonly targetPoint: Vec3;
    readonly surfaceNormal: Vec3;
    readonly ledgeHeight: number;
  }

  export interface GroundInfo {
    readonly grounded: boolean;
    readonly slopeAngleDeg: number;
    readonly groundDistance: number;
    readonly surfaceMaterial?: string;
    readonly wallContactNormal?: Vec3;
  }

  export interface CameraLayerPatch {
    localOffset?: Vec3;
    worldTarget?: Vec3;
    overridePos?: Vec3;
    lookAt?: Vec3;
    lockPlayerMovement?: boolean;
    fovOffset?: number;
    fovMultiplier?: number;
    rollDeg?: number;
    traumaShake?: number;
    orbitDistance?: number;
    pitchMinDeg?: number;
    pitchMaxDeg?: number;
  }

  export interface PhysicsApi {
    getVelocity(r: FormId): Vec3;
    setVelocity(r: FormId, vel: Vec3): void;
    addImpulse(r: FormId, impulse: Vec3): void;
    setGravityScale(spec: LayerSpec, r: FormId, scale: number): void;
    setAirControl(spec: LayerSpec, scale: number): void;
    setSpeedMultiplier(spec: LayerSpec, r: FormId, scale: number): void;
    setFrictionScale(spec: LayerSpec, r: FormId, scale: number): void;
    setAirDrag(spec: LayerSpec, r: FormId, drag: number, glideLift: number): void;
    setTimeScale(spec: LayerSpec, worldScale: number, playerScale: number): void;
    sweepCapsule(from: Vec3, to: Vec3, radius: number, height: number): SweepHit | undefined;
    findLedge(origin: Vec3, forward: Vec3, maxHeight: number, maxReach: number): LedgeHit | undefined;
    groundInfo(r: FormId): GroundInfo;
    attachTether(r: FormId, anchorPos: Vec3, restLength: number, stiffness: number, damping: number, mode?: SwingMode): OwnedHandle;
    updateTether(handle: OwnedHandle, anchorPos: Vec3, restLength: number): void;
    detachTether(handle: OwnedHandle): void;
    applyRadialImpulse(origin: Vec3, radius: number, force: number, falloff?: FalloffMode, upwardLift?: number, affectActors?: boolean): number;
    setRagdoll(r: FormId, enabled: boolean): void;
    grabRef(r: FormId, holdPoint: Vec3, stiffness: number, damping: number): OwnedHandle;
    updateGrab(handle: OwnedHandle, holdPoint: Vec3): void;
    releaseGrab(handle: OwnedHandle, throwImpulse?: Vec3 | null): void;
  }

  export interface InputApi {
    registerAction(name: string, defaultBind: string): OwnedHandle;
    isPressed(name: string): boolean;
    justPressed(name: string): boolean;
    justReleased(name: string): boolean;
    axis(kind: AxisKind): number;
    consumeControl(controlName: string): void;
  }

  export interface CameraApi {
    setLayer(spec: LayerSpec, patch: CameraLayerPatch): void;
    clearLayer(name: string): boolean;
  }

  export interface AnimApi {
    play(r: FormId, assetOrKf: string, layer?: number, blendIn?: number, speed?: number, loop?: boolean): OwnedHandle;
    stop(handle: OwnedHandle, blendOut?: number): void;
    attachPropToBone(r: FormId, boneName: string, meshAsset: string, localTransform: Transform): OwnedHandle;
  }

  export interface SpatialApi {
    actorsInRadius(pos: Vec3, radius: number, maxCount?: number): FormId[];
    refsInRadius(pos: Vec3, radius: number, formTypes?: readonly string[] | null, maxCount?: number): FormId[];
    findNavmeshPath(from: Vec3, to: Vec3): Vec3[];
    sampleTerrainHeight(x: number, y: number): number | undefined;
    getBiome(pos: Vec3): string | undefined;
    raycast(from: Vec3, to: Vec3): SweepHit | undefined;
  }

  export interface EventsV02Api {
    subscribe(kind: EventKindV02): void;
    unsubscribe(kind: EventKindV02): void;
  }

  export interface Api {
    readonly log: {
      trace(message: string): void;
      debug(message: string): void;
      info(message: string): void;
      warn(message: string): void;
      error(message: string): void;
    };
    readonly random: {
      nextU32(): number;
      nextF32(): number;
    };
    readonly storage: {
      get(key: string): string | undefined;
      set(key: string, value: string): void;
      remove(key: string): void;
    };
    readonly config: {
      getInt(key: string): number | undefined;
      getFloat(key: string): number | undefined;
      getBool(key: string): boolean | undefined;
      getText(key: string): string | undefined;
    };
    readonly script: {
      registerFunction(name: string, params: readonly ScriptParam[], returns: ParamKind): number;
      call(name: string, onRef?: FormId | null, args?: readonly ScriptValue[] | null): ScriptValue;
    };
    readonly events: {
      subscribe(kind: EventKind, subject?: FormId, form?: FormId): void;
      unsubscribe(kind: EventKind, subject?: FormId, form?: FormId): void;
    };
    readonly hooks: {
      register(kind: HookKind): void;
    };
    readonly ui: {
      showMessage(message: string): void;
    };
    readonly globals: {
      get(id: FormId): number;
      set(id: FormId, value: number): void;
    };
    readonly quests: {
      stage(id: FormId): number;
      isStageDone(id: FormId, stage: number): boolean;
      isRunning(id: FormId): boolean;
      variable(id: FormId, name: string): ScriptValue;
      setStage(id: FormId, stage: number): void;
      setVariable(id: FormId, name: string, value: ScriptValue): void;
      start(id: FormId): void;
      stop(id: FormId): void;
    };
    readonly actors: {
      getAv(id: FormId, av: string): number;
      getBaseAv(id: FormId, av: string): number;
      isDead(id: FormId): boolean;
      level(id: FormId): number;
      race(id: FormId): FormId;
      isFemale(id: FormId): boolean;
      factionRank(id: FormId, faction: FormId): number | undefined;
      equipped(id: FormId): FormId[];
      inCombat(id: FormId): boolean;
      combatTarget(id: FormId): FormId | undefined;
      setAv(id: FormId, av: string, value: number): void;
      modAv(id: FormId, av: string, delta: number): void;
      damageAv(id: FormId, av: string, value: number): void;
      restoreAv(id: FormId, av: string, value: number): void;
      equip(id: FormId, item: FormId, silent?: boolean): void;
      unequip(id: FormId, item: FormId, silent?: boolean): void;
      kill(id: FormId, killer?: FormId): void;
      startCombat(id: FormId, target: FormId): void;
    };
    readonly inventory: {
      count(holder: FormId, item: FormId): number;
      items(holder: FormId): InventoryStack[];
      add(holder: FormId, item: FormId, count: number, silent?: boolean): void;
      remove(holder: FormId, item: FormId, count: number, silent?: boolean): void;
    };
    readonly forms: {
      resolve(plugin: string, localId: number): FormId;
      byEditorId(name: string): FormId | undefined;
      value(id: FormId): { readonly form: FormId };
    };
    /** Present only when `codemod.toml` declares `api = "0.2"`. Undefined under `api = "0.1"`. */
    readonly modScope?: ModScope;
    readonly weather?: WeatherApi;
    readonly vfx?: VfxApi;
    readonly audio?: AudioApi;
    readonly physics?: PhysicsApi;
    readonly input?: InputApi;
    readonly camera?: CameraApi;
    readonly anim?: AnimApi;
    readonly spatial?: SpatialApi;
    readonly eventsV02?: EventsV02Api;
    readonly hudOverlay?: HudOverlayApi;
    readonly combat?: CombatPipelineApi;
    readonly content?: ContentApi;
    readonly aiPatrols?: AiPatrolsApi;
    readonly ai?: AiPatrolsApi;
    readonly dialogueAudio?: DialogueAudioApi;
    readonly dialogue?: DialogueAudioApi;
    readonly questsWorld?: QuestsWorldApi;
    readonly rpgEconomy?: RpgEconomyApi;
    readonly statusEffects?: StatusEffectsApi;
    readonly vehicles?: VehiclesApi;
  }

  export interface Rgba { r: number; g: number; b: number; a?: number; }
  export type TextAlign = "left" | "center" | "right";
  export interface ScreenPoint {
    readonly x: number;
    readonly y: number;
    readonly depth: number;
    readonly onScreen: boolean;
  }
  export interface HudRectSpec {
    x: number; y: number; w: number; h: number;
    fill?: Rgba; borderWidth?: number; borderColor?: Rgba; zOrder?: number; ttlSecs?: number;
  }
  export interface HudBarSpec {
    x: number; y: number; w: number; h: number; value: number;
    fill?: Rgba; bg?: Rgba; borderColor?: Rgba; label?: string; zOrder?: number; ttlSecs?: number;
  }
  export interface HudTextSpec {
    x: number; y: number; text: string; fontSize?: number; color?: Rgba;
    align?: TextAlign; shadow?: boolean; zOrder?: number; ttlSecs?: number;
  }
  export interface HudIconSpec {
    asset: string; x: number; y: number; w: number; h: number;
    tint?: Rgba; zOrder?: number; ttlSecs?: number;
  }
  export interface RadialEntry { id: string; label: string; icon?: string; color?: Rgba; }
  export interface RadialMenuSpec {
    centerX?: number; centerY?: number; innerRadius?: number; outerRadius?: number;
    entries: RadialEntry[]; zOrder?: number;
  }
  export type DamageKind = "ballistic" | "melee" | "explosion" | "projectile" | "fall" | "trap" | "other";
  export interface PreDamageEvent {
    readonly attacker?: FormId;
    readonly target: FormId;
    readonly baseDamage: number;
    readonly weapon?: FormId;
    readonly damageKind: DamageKind;
    readonly isCritical: boolean;
    readonly isHeadshot: boolean;
    readonly hitPos?: Vec3;
  }
  export interface DamageDecision {
    scale?: number; flatDelta?: number; cancel?: boolean; reflectToAttacker?: number;
  }
  export interface ProjectileSpec {
    visual: FormId | string | { asset: string } | { form: FormId };
    origin: Vec3; direction: Vec3; speed?: number; gravityScale?: number;
    homingTarget?: FormId; homingTurnRate?: number; maxBounces?: number;
    damage?: number; shooter?: FormId; impactRadius?: number; impactColor?: Rgba;
    lifetimeSecs?: number;
  }
  export interface HudOverlayApi {
    worldToScreen(pos: Vec3): ScreenPoint | null;
    drawRect(spec: HudRectSpec): OwnedHandle;
    updateRect(handle: OwnedHandle, spec: HudRectSpec): void;
    drawBar(spec: HudBarSpec): OwnedHandle;
    updateBar(handle: OwnedHandle, spec: HudBarSpec): void;
    drawText(spec: HudTextSpec): OwnedHandle;
    updateText(handle: OwnedHandle, spec: HudTextSpec): void;
    drawIcon(spec: HudIconSpec): OwnedHandle;
    drawRadialMenu(spec: RadialMenuSpec): OwnedHandle;
  }
  export interface CombatPipelineApi {
    subscribePreDamage(): void;
    unsubscribePreDamage(): void;
    onPreDamage(cb: (event: PreDamageEvent) => DamageDecision | void): void;
    spawnProjectile(spec: ProjectileSpec): OwnedHandle;
  }

  export interface RuntimeFormResult {
    handle: OwnedHandle;
    formId: FormId;
  }
  export interface SpawnedRefResult {
    handle: OwnedHandle;
    refId: FormId;
  }
  export type MoveSpeed = "walk" | "jog" | "run";
  export type DialogueCheck =
    | { kind: "skill"; av: number; threshold: number }
    | { kind: "special"; av: number; threshold: number }
    | { kind: "caps"; amount: number };
  export interface DialogueChoice {
    id: string;
    text: string;
    check?: DialogueCheck;
    goodbye?: boolean;
  }
  export interface DialogueChoiceEvent {
    npc: FormId;
    nodeId: string;
    choiceId: string;
    checkPassed: boolean;
  }
  export interface DialogueResponse {
    nextNodeId?: string;
    text?: string;
    choices?: DialogueChoice[];
    close?: boolean;
    audioAsset?: string;
    durationSecs?: number;
  }
  export interface ContentApi {
    defineWeapon(spec: Record<string, unknown>): RuntimeFormResult;
    defineAmmo(spec: Record<string, unknown>): RuntimeFormResult;
    defineArmor(spec: Record<string, unknown>): RuntimeFormResult;
    defineConsumable(spec: Record<string, unknown>): RuntimeFormResult;
    defineMisc(spec: Record<string, unknown>): RuntimeFormResult;
    definePerk(spec: Record<string, unknown>): RuntimeFormResult;
    defineFaction(spec: Record<string, unknown>): RuntimeFormResult;
    defineNpc(spec: Record<string, unknown>): RuntimeFormResult;
    defineWorldObject(spec: Record<string, unknown>): RuntimeFormResult;
    resolveRuntimeForm(key: string): FormId | undefined;
    spawnWorldRef(spec: Record<string, unknown>): SpawnedRefResult;
    injectLeveledItem(listId: FormId, item: FormId, level: number, count: number): OwnedHandle;
    injectLeveledActor(listId: FormId, actorBase: FormId, level: number, count: number): OwnedHandle;
    patchFormLayer(form: FormId, spec: LayerSpec, patch: Record<string, unknown>): void;
    clearFormLayer(name: string): boolean;
  }
  export interface AiPatrolsApi {
    orderFollow(actor: FormId, target: FormId, distance: number): OwnedHandle;
    orderPatrol(actor: FormId, waypoints: Vec3[], loopRoute: boolean, speed?: MoveSpeed, waitSecs?: number): OwnedHandle;
    orderGuard(actor: FormId, pos: Vec3, radius: number): OwnedHandle;
    orderMoveTo(actor: FormId, pos: Vec3, speed?: MoveSpeed): OwnedHandle;
    orderSandbox(actor: FormId, pos: Vec3, radius: number): OwnedHandle;
    orderAttack(actor: FormId, target: FormId): OwnedHandle;
    clearOrders(actor: FormId): boolean;
    setCompanion(actor: FormId, enabled: boolean): void;
    setAggression(spec: LayerSpec, actor: FormId, value: number): void;
    setConfidence(spec: LayerSpec, actor: FormId, value: number): void;
    registerEncounterSpawner(spec: Record<string, unknown>): OwnedHandle;
  }
  export interface DialogueAudioApi {
    registerDialogueRoot(target: { actorRef?: FormId; actorBase?: FormId }, nodeId: string, greeting: string, choices: DialogueChoice[]): OwnedHandle;
    openDialogue(npc: FormId, nodeId: string): void;
    registerActivatorPrompt(target: { worldRef?: FormId; baseForm?: FormId }, promptText: string, verb: string): OwnedHandle;
    sayLine(actor: FormId, text: string, audioAsset?: string | null, durationSecs?: number): void;
  }
  export interface QuestsWorldApi {
    registerQuest(spec: { questKey: string; title: string; description?: string; priority?: number; active?: boolean }): OwnedHandle;
    setQuestStage(questKey: string, stage: number, logEntry?: string | null): void;
    setQuestObjective(questKey: string, objId: number, text: string, target: FormId | { ref?: FormId; worldspace?: FormId; position?: Vec3 } | null, state: "active" | "completed" | "failed"): void;
    registerMapMarker(spec: { markerKey: string; worldspace: FormId; position: Vec3; name: string; iconKind?: number; discovered?: boolean; fastTravelEnabled?: boolean }): OwnedHandle;
  }
  export interface RpgEconomyApi {
    defineRecipe(spec: { recipeKey: string; name: string; station: "workbench" | "campfire" | "reloading-bench"; ingredients: Array<{ item: FormId; count: number }>; output: { item: FormId; count: number }; requiredSkill?: { av: number; level: number }; requiredPerk?: FormId }): OwnedHandle;
    registerVendor(spec: { npc: FormId; stock: Array<{ item: FormId; count: number }>; caps?: number; restockHours?: number }): OwnedHandle;
    openBarter(npc: FormId): void;
    defineNote(spec: { noteKey: string; title: string; text?: string; audioAsset?: string | null }): OwnedHandle;
    openTerminal(spec: { pageId: string; title: string; header?: string; body?: string; entries: Array<{ id: string; label: string; lockedLabel?: string | null; enabled?: boolean }> }): OwnedHandle;
    closeTerminal(handle: OwnedHandle): void;
  }
  export interface StatusEffectsApi {
    defineEffect(spec: { effectKey: string; name: string; category: "buff" | "debuff" | "chem" | "disease"; icon?: string | null; tint?: number; modifiers: Array<{ av: number; delta: number }>; tickIntervalSecs?: number }): OwnedHandle;
    applyEffect(actor: FormId, effectKey: string, durationSecs: number, magnitude?: number): void;
    clearEffect(actor: FormId, effectKey: string): boolean;
  }
  export interface Quat { x: number; y: number; z: number; w: number }
  export interface VehiclesApi {
    defineVehicle(spec: {
      vehicleKey: string;
      name: string;
      asset: string;
      driveKind: "wheeled" | "bike" | "hover-boat" | "vtol-aircraft";
      mass: number;
      halfExtents: Vec3;
      comOffset?: Vec3;
      wheels: Array<{ mount: Vec3; radius: number; travel: number; stiffness: number; damping: number; steerable: boolean; driven: boolean; maxSteerRad: number; grip: number }>;
      seats: Array<{ role: "driver" | "passenger" | "gunner"; localPos: Vec3; exitOffset: Vec3 }>;
      trunkCapacity?: number;
      tuning?: Record<string, number>;
    }): void;
    spawnVehicle(vehicleKey: string, pos: Vec3, rot?: Quat): OwnedHandle;
    setControls(handle: OwnedHandle, controls: { throttle?: number; steer?: number; brake?: number; handbrake?: boolean; pitch?: number; roll?: number; lift?: number }): void;
    applyForce(handle: OwnedHandle, force: Vec3, localPoint?: Vec3): void;
    applyTorque(handle: OwnedHandle, torque: Vec3): void;
    setPartTransform(handle: OwnedHandle, partName: string, localPos?: Vec3, localRot?: Quat, localScale?: Vec3): void;
    mountActor(handle: OwnedHandle, seatIndex: number, actor: FormId): void;
    dismountActor(handle: OwnedHandle, actor: FormId): void;
    openVehicleTrunk(handle: OwnedHandle): void;
    getVehicleState(handle: OwnedHandle): { pos: Vec3; rot: Quat; linearVel: Vec3; angularVel: Vec3; speedKmh: number; rpm: number; altitude: number; submerged: number; wheels: Array<{ grounded: boolean; slip: number; travel: number; contactPos: Vec3; spinRad: number }> };
    aiDriveTo(handle: OwnedHandle, spec: {
      waypoints: Vec3[];
      /** Target maximum speed in km/h (consistent with `speedKmh`). */
      maxSpeed?: number;
      loopRoute?: boolean;
      arrivalRadius?: number;
      cruiseAltitude?: number;
    }): void;
    clearAiDrive(handle: OwnedHandle): void;
    attachVehicleJoint(spec: {
      kind: "hitch" | "tow-chain" | "winch";
      vehicleA: OwnedHandle;
      vehicleB?: OwnedHandle;
      worldRef?: FormId;
      anchorA?: Vec3;
      anchorB?: Vec3;
      restLength?: number;
      breakForce?: number;
      winchSpeed?: number;
    }): OwnedHandle;
    detachVehicleJoint(handle: OwnedHandle): void;
    setWinchLength(handle: OwnedHandle, restLength: number): void;
  }

  // API 0.3 Pillar 1 (net.sync / events): Co-op & Multiplayer Mod Sync
  export interface NetOwnedHandle {
    readonly __netOwnedHandleBrand: unique symbol;
  }

  export type ModSyncStatus = "matching" | "missing" | "version-mismatch";
  export type ReplicatedEntityKind = "weather" | "quest" | "vehicle" | "prop" | "custom";
  export type EventKindV03 =
    | "net-message"
    | "replicated-state-changed"
    | "replicated-entity-updated"
    | "peer-joined"
    | "peer-left"
    | "portal-traversed"
    | "interop-topic"
    | "ui-menu"
    | "sim-agent-tick"
    | "sim-agent-materialized"
    | "sim-agent-dematerialized";

  export interface PeerInfo {
    peerId: number;
    name: string;
    isHost: boolean;
    pingMs: number;
  }

  export interface ModSyncEntry {
    peerId: number;
    modId: string;
    version: string;
    sha256: string;
    status: ModSyncStatus;
  }

  export interface LobbyStatus {
    connected: boolean;
    isHost: boolean;
    localPeerId: number;
    peers: PeerInfo[];
    modSync: ModSyncEntry[];
  }

  export interface ReplicatedEntitySpec {
    entityKey: string;
    kind: ReplicatedEntityKind;
    pos: Vec3;
    rot: { x: number; y: number; z: number; w: number };
    vel?: Vec3;
    meta?: Uint8Array | number[] | string;
  }

  export interface ReplicatedEntityState {
    entityKey: string;
    ownerMod: string;
    kind: ReplicatedEntityKind;
    pos: Vec3;
    rot: { x: number; y: number; z: number; w: number };
    vel: Vec3;
    meta: Uint8Array;
    seq: number;
  }

  export interface CoopNetApi {
    getLobbyStatus(): LobbyStatus;
    sendToPeer(peerId: number, channel: string, payload: Uint8Array | number[] | string, reliable: boolean): void;
    sendToHost(channel: string, payload: Uint8Array | number[] | string, reliable: boolean): void;
    broadcast(channel: string, payload: Uint8Array | number[] | string, reliable: boolean): void;
    setReplicatedState(tableKey: string, entryKey: string, value: Uint8Array | number[] | string): void;
    deleteReplicatedState(tableKey: string, entryKey: string): void;
    getReplicatedState(tableKey: string, entryKey: string): Uint8Array | null;
    listReplicatedKeys(tableKey: string): string[];
    registerReplicatedEntity(spec: ReplicatedEntitySpec): NetOwnedHandle;
    updateReplicatedEntity(
      handle: NetOwnedHandle,
      pos: Vec3,
      rot: { x: number; y: number; z: number; w: number },
      vel: Vec3,
      meta?: Uint8Array | number[] | string | null,
    ): void;
    removeReplicatedEntity(handle: NetOwnedHandle): void;
    getReplicatedEntity(entityKey: string): ReplicatedEntityState | null;
    listReplicatedEntities(): ReplicatedEntityState[];
  }

  export interface EventsV03Api {
    subscribe(kind: EventKindV03): void;
    unsubscribe(kind: EventKindV03): void;
  }

  // API 0.3 Pillar 2 (world.build): Zero-ESP Interiors, Door Portals, Navmesh & Terrain Sculpting
  export interface WorldOwnedHandle { readonly __worldHandleBrand: unique symbol; }
  export type TerrainBrushKind = "raise" | "lower" | "flatten" | "smooth";

  export interface SpawnPoint { pos: Vec3; yaw: number; }

  export interface InteriorCellSpec {
    cellKey: string;
    name: string;
    boundsMin: Vec3;
    boundsMax: Vec3;
    ambientColor: Rgba;
    ambientIntensity: number;
    fogColor: Rgba;
    fogNear: number;
    fogFar: number;
    ambientAudio?: string | null;
    defaultSpawn: SpawnPoint;
    shellAsset?: string | null;
    allowFastTravel?: boolean;
  }

  export interface DoorPortalSpec {
    portalKey: string;
    srcCell?: string | null;
    srcPos: Vec3;
    srcRadius: number;
    srcRef?: number | null;
    dstCell?: string | null;
    dstPos: Vec3;
    dstYaw: number;
    promptText: string;
    visualAsset?: string | null;
  }

  export interface NavmeshQuad { p0: Vec3; p1: Vec3; p2: Vec3; p3: Vec3; }

  export interface NavmeshRegionSpec {
    regionKey: string;
    cell?: string | null;
    boundsMin: Vec3;
    boundsMax: Vec3;
    surfaces: NavmeshQuad[];
  }

  export interface TerrainSculptSpec {
    brush: TerrainBrushKind;
    center: Vec3;
    radius: number;
    deltaHeight: number;
    falloff: number;
    splatColor?: Rgba | null;
  }

  export interface WorldBuilderApi {
    defineInteriorCell(spec: InteriorCellSpec): WorldOwnedHandle;
    registerDoorPortal(spec: DoorPortalSpec): WorldOwnedHandle;
    teleportToInterior(cellKey: string, pos?: Vec3 | null, yaw?: number | null): void;
    exitInterior(): void;
    bakeNavmeshRegion(spec: NavmeshRegionSpec): WorldOwnedHandle;
    clearNavmeshRegion(handle: WorldOwnedHandle): void;
    setTerrainSculptLayer(layer: string, spec: TerrainSculptSpec): void;
    clearTerrainSculptLayer(layer: string): void;
  }

  // API 0.3 Pillar 3 (render.shader): Naga-Validated Post-Process Shaders, RTT Cameras & PBR Material Overrides
  export interface RenderFxOwnedHandle { readonly __renderFxHandleBrand: unique symbol; }

  export interface PostShaderSpec {
    shaderKey: string;
    wgslSource: string;
    priority?: number;
    params?: number[];
  }

  export interface RenderCameraSpec {
    cameraKey: string;
    pos: Vec3;
    rot: Quat;
    fovDeg: number;
    width: number;
    height: number;
    updateHz: number;
  }

  export interface HudRttSpec {
    x: number;
    y: number;
    w: number;
    h: number;
    borderColor?: Rgba | null;
    borderWidth?: number;
    zOrder?: number;
    label?: string | null;
  }

  export type MaterialTarget =
    | { kind: "world-ref"; id: number }
    | { kind: "mesh-handle"; handle: OwnedHandle }
    | { kind: "form"; id: number }
    | { kind: "global-wetness" };

  export interface MaterialOverrideSpec {
    target: MaterialTarget;
    roughnessScale?: number | null;
    metallicOverride?: number | null;
    wetness?: number | null;
    snowAmount?: number | null;
    emissiveColor?: Rgba | null;
    emissivePulseHz?: number | null;
    hologramDissolve?: number | null;
  }

  export interface RenderFxApi {
    registerPostShader(spec: PostShaderSpec): RenderFxOwnedHandle;
    updatePostShaderUniforms(handle: RenderFxOwnedHandle, params: number[], enabled: boolean): void;
    removePostShader(handle: RenderFxOwnedHandle): void;
    createRenderCamera(spec: RenderCameraSpec): RenderFxOwnedHandle;
    updateRenderCamera(handle: RenderFxOwnedHandle, pos: Vec3, rot: Quat, fovDeg: number, enabled: boolean): void;
    bindRenderCameraToHud(camHandle: RenderFxOwnedHandle, rect: HudRttSpec): RenderFxOwnedHandle;
    bindRenderCameraToMesh(camHandle: RenderFxOwnedHandle, meshHandle: OwnedHandle, partName?: string | null): void;
    destroyRenderCamera(handle: RenderFxOwnedHandle): void;
    setMaterialOverrideLayer(layer: string, spec: MaterialOverrideSpec): void;
    clearMaterialOverrideLayer(layer: string): void;
  }

  // API 0.3 Pillar 4 (interop.export / interop.call): Mod-to-Mod Public Interop
  export interface ExportedFnInfo {
    modId: string;
    fnName: string;
    schemaHint: string;
  }

  export interface LoadedModInfo {
    modId: string;
    version: string;
    api: string;
  }

  export interface ModInteropApi {
    exportFunction(fnName: string, schemaHint?: string | null): void;
    unexportFunction(fnName: string): void;
    publishTopic(topic: string, payload: Uint8Array | string): number;
    subscribeTopic(publisherModId: string, topic: string): void;
    unsubscribeTopic(publisherModId: string, topic: string): void;
    callMod(targetModId: string, fnName: string, payload: Uint8Array | string): Uint8Array;
    listModExports(targetModId?: string | null): ExportedFnInfo[];
    listLoadedMods(): LoadedModInfo[];
    onInteropCall(
      handler: ((callerModId: string, fnName: string, payload: Uint8Array) => Uint8Array | string) | null | undefined,
    ): void;
  }

  // API 0.3 Pillar 5 (anim.rig): Skinned glTF Rigs, Procedural IK & Active Ragdolls
  export interface AnimIkOwnedHandle {
    readonly __brand: "AnimIkOwnedHandle";
  }

  export interface SkinnedRigSpec {
    assetPath: string;
    pos: Vec3;
    rot?: Quat;
    scale?: number;
    initialClip?: string | null;
    looping?: boolean;
    speed?: number;
  }

  export type IkSolver = "two-bone" | "fabrik";
  export type IkLimb = "left-arm" | "right-arm" | "left-leg" | "right-leg" | "head-look" | "custom-chain";
  export type IkSubject =
    | { kind: "actor"; id: number }
    | { kind: "rig"; handle: AnimIkOwnedHandle };

  export interface IkTargetSpec {
    subject: IkSubject;
    solver: IkSolver;
    limb: IkLimb;
    chainBones?: string[];
    targetPos: Vec3;
    poleVec?: Vec3 | null;
    weight?: number;
    iterations?: number;
  }

  export type RagdollBoneGroup = "upper-body" | "head" | "left-arm" | "right-arm" | "torso" | "full-body";

  export interface ActiveRagdollSpec {
    actor: number;
    boneGroup: RagdollBoneGroup;
    blendWeight: number;
    stiffness: number;
    damping: number;
    maxAngleDeg: number;
  }

  export interface AnimIkApi {
    spawnSkinnedRig(spec: SkinnedRigSpec): AnimIkOwnedHandle;
    setRigTransform(handle: AnimIkOwnedHandle, pos: Vec3, rot: Quat, scale: number): void;
    playRigClip(handle: AnimIkOwnedHandle, clipName: string, weight: number, speed: number, looping: boolean, blendSecs: number): void;
    stopRigClip(handle: AnimIkOwnedHandle, clipName: string, blendOutSecs: number): void;
    setRigJointOverride(handle: AnimIkOwnedHandle, jointName: string, rotEulerDeg: Vec3, posOffset: Vec3, weight: number): void;
    clearRigJointOverride(handle: AnimIkOwnedHandle, jointName: string): void;
    destroySkinnedRig(handle: AnimIkOwnedHandle): void;
    setIkTarget(layer: string, spec: IkTargetSpec): void;
    clearIkTarget(layer: string): void;
    clearAllIkTargets(): void;
    setActiveRagdoll(layer: string, spec: ActiveRagdollSpec): void;
    impulseActiveRagdoll(actor: number, boneGroup: RagdollBoneGroup, impulse: Vec3, durationSecs: number): void;
    clearActiveRagdoll(layer: string): void;
  }

  // API 0.3 Pillar 6 (ui.menus): Full Interactive UI Framework
  export interface UiMenuOwnedHandle {
    readonly __brand: "UiMenuOwnedHandle";
  }

  export type UiLayoutMode = "flex-column" | "flex-row" | "grid";
  export type UiMenuEventKind =
    | "clicked"
    | "tab-changed"
    | "slider-changed"
    | "toggle-changed"
    | "text-changed"
    | "text-submitted"
    | "list-selected"
    | "grid-dropped"
    | "panel-closed";

  export interface UiPanelSpec {
    panelKey: string;
    title?: string;
    x: number;
    y: number;
    w: number;
    h: number;
    modal?: boolean;
    layout?: UiLayoutMode;
    gridColumns?: number;
    bgColor?: Rgba;
    borderColor?: Rgba;
    accentColor?: Rgba;
    visible?: boolean;
  }

  export interface UiListItem {
    id: string;
    label: string;
    sublabel?: string | null;
    badge?: string | null;
  }

  export interface UiGridSlot {
    index: number;
    itemId: string;
    label?: string;
    count?: number;
    iconPath?: string | null;
    tint?: Rgba | null;
  }

  export interface UiWidgetSpec {
    widgetId: string;
    kind: "label" | "tabs" | "button" | "slider" | "toggle" | "text-input" | "scroll-list" | "inventory-grid" | "preview-3d";
    parentTab?: number | null;
    order?: number;
    gridSpan?: number;
    text?: string;
    fontSize?: number;
    color?: Rgba;
    align?: TextAlign;
    labels?: string[];
    activeIndex?: number;
    label?: string;
    enabled?: boolean;
    accent?: boolean;
    min?: number;
    max?: number;
    step?: number;
    value?: number;
    checked?: boolean;
    placeholder?: string;
    maxLen?: number;
    items?: UiListItem[];
    selectedId?: string | null;
    maxHeightPx?: number;
    cols?: number;
    rows?: number;
    slots?: UiGridSlot[];
    assetPath?: string;
    widthPx?: number;
    heightPx?: number;
    yawDeg?: number;
    pitchDeg?: number;
    zoom?: number;
    autoSpinDegPerSec?: number;
    bgColor?: Rgba;
  }

  export type UiWidgetValue =
    | { kind: "text"; value: string }
    | { kind: "slider"; value: number }
    | { kind: "toggle"; value: boolean }
    | { kind: "active-tab"; value: number }
    | { kind: "list-selection"; value?: string | null }
    | { kind: "grid-slots"; slots: UiGridSlot[] }
    | { kind: "preview-angles"; yawDeg: number; pitchDeg: number; zoom: number };

  export interface UiMenusApi {
    createPanel(spec: UiPanelSpec): UiMenuOwnedHandle;
    setPanelVisible(panel: UiMenuOwnedHandle, visible: boolean): void;
    upsertWidget(panel: UiMenuOwnedHandle, widget: UiWidgetSpec): void;
    removeWidget(panel: UiMenuOwnedHandle, widgetId: string): void;
    setWidgetValue(panel: UiMenuOwnedHandle, widgetId: string, value: UiWidgetValue): void;
    destroyPanel(panel: UiMenuOwnedHandle): void;
  }

  // API 0.3 Pillar 8 (world.sim): Off-Screen A-Life Simulation & Spatial Acoustic Reverb Zones
  export interface WorldSimOwnedHandle {
    readonly __brand: "WorldSimOwnedHandle";
  }

  export type SimAgentKind = "caravan" | "squad" | "creature" | "vehicle" | "economy-node";
  export type SimAgentState = "virtual-offscreen" | "materialized-online";
  export type ReverbZoneShape = "box" | "sphere";
  export type ReverbPreset =
    | "none"
    | "cave"
    | "canyon"
    | "metal-vault"
    | "stone-corridor"
    | "sewer-pipe"
    | "auditorium"
    | "hangar"
    | "underwater"
    | "mountains"
    | "city"
    | "small-room"
    | "large-room";

  export interface SimAgentSpec {
    agentKey: string;
    kind: SimAgentKind;
    worldId?: number;
    pos: Vec3;
    route?: Vec3[];
    speed?: number;
    streamInRadius?: number;
    streamOutRadius?: number;
    tickIntervalSecs?: number;
    factionId?: number | null;
    actorForm?: number | null;
    payload?: Uint8Array | string;
  }

  export interface SimAgentPatch {
    pos?: Vec3;
    route?: Vec3[];
    speed?: number;
    payload?: Uint8Array | string;
  }

  export interface SimAgentSnapshot {
    handle: WorldSimOwnedHandle;
    agentKey: string;
    kind: SimAgentKind;
    state: SimAgentState;
    worldId: number;
    pos: Vec3;
    yaw: number;
    waypointIndex: number;
    materializedRef: number | null;
    payload: Uint8Array;
  }

  export interface ReverbZoneSpec {
    worldId?: number;
    cellId?: number | null;
    center: Vec3;
    halfExtents: Vec3;
    shape?: ReverbZoneShape;
    preset: ReverbPreset;
    wetScale?: number;
    occlusionBoost?: number;
    priority?: number;
    fadeDistance?: number;
  }

  export interface ActiveReverbInfo {
    modId: string;
    layer: string;
    preset: ReverbPreset;
    wetScale: number;
    occlusionBoost: number;
    blendFactor: number;
  }

  export interface WorldSimApi {
    registerSimAgent(spec: SimAgentSpec): WorldSimOwnedHandle;
    updateSimAgent(handle: WorldSimOwnedHandle, patch: SimAgentPatch): void;
    getSimAgent(handle: WorldSimOwnedHandle): SimAgentSnapshot | null;
    listSimAgents(): SimAgentSnapshot[];
    unregisterSimAgent(handle: WorldSimOwnedHandle): void;
    setReverbZone(layer: string, spec: ReverbZoneSpec): void;
    clearReverbZone(layer: string): void;
    clearAllReverbZones(): void;
    getActiveReverbZone(): ActiveReverbInfo | null;
  }

  export interface Api {
    readonly coopNet?: CoopNetApi;
    readonly worldBuilder?: WorldBuilderApi;
    readonly renderFx?: RenderFxApi;
    readonly modInterop?: ModInteropApi;
    readonly animIk?: AnimIkApi;
    readonly uiMenus?: UiMenusApi;
    readonly worldSim?: WorldSimApi;
    readonly eventsV03?: EventsV03Api;
  }
}

declare const nvforever: NVForever.Api;
declare const nvf: NVForever.Api;

// Optional lifecycle callbacks implemented by the mod script on globalThis:
declare function onInit(): void;
declare function onEvent(kind: NVForever.EventKind, data: Record<string, unknown>): void;
declare function onEventV02(kind: NVForever.EventKindV02, data: Record<string, unknown>): void;
declare function onEventV03(event: Record<string, unknown>): void;
declare function onInteropCall(
  callerModId: string,
  fnName: string,
  payload: Uint8Array,
): Uint8Array | string;
declare function onPreDamage(event: NVForever.PreDamageEvent): NVForever.DamageDecision | void;
declare function onDialogueChoice(event: NVForever.DialogueChoiceEvent): NVForever.DialogueResponse | void;
declare function onCall(
  id: number,
  args: NVForever.ScriptValue[],
  context: NVForever.CallContext,
): NVForever.ScriptValue;
declare function onHook(
  kind: NVForever.HookKind,
  data: Record<string, unknown> & { readonly base: number },
): number | null | undefined;
declare function onConfigChanged(key: string): void;
declare function onShutdown(): void;
