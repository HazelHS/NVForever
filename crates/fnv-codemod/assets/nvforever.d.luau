--!strict
-- NVForever Code Mods Luau API Type Declarations (API 0.1 + API 0.2)
-- Point luau-lsp at this file (definitionFiles) for full autocomplete & typechecking.

export type FormId = number
export type ScriptValue = nil | number | string | { form: FormId }

export type ParamKind = "int" | "number" | "form" | "ref" | "text" | "actor-value" | "any"

export type ScriptParam = {
    name: string,
    kind: ParamKind,
    optional: boolean?,
}

export type CallContext = {
    calling_ref: FormId?,
    self_ref: FormId?,
    unit: string,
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
    | "tick"

export type HookKind =
    | "damage"
    | "hit-chance"
    | "barter-price"
    | "xp-reward"
    | "loot-roll"
    | "fall-damage"

export type InventoryStack = {
    item: FormId,
    count: number,
}

export type ErrorCode =
    | "not-found"
    | "wrong-type"
    | "not-loaded"
    | "invalid-arg"
    | "denied"
    | "wrong-stage"
    | "failed"

export type HostError = {
    code: ErrorCode,
    message: string,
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

declare class OwnedHandle
end

declare log: {
    trace: (message: string) -> (),
    debug: (message: string) -> (),
    info: (message: string) -> (),
    warn: (message: string) -> (),
    error: (message: string) -> (),
}

declare random: {
    next_u32: () -> number,
    next_f32: () -> number,
}

declare storage: {
    get: (key: string) -> string?,
    set: (key: string, value: string) -> (),
    remove: (key: string) -> (),
}

declare config: {
    get_int: (key: string) -> number?,
    get_float: (key: string) -> number?,
    get_bool: (key: string) -> boolean?,
    get_text: (key: string) -> string?,
}

declare script: {
    register_function: (name: string, params: { ScriptParam }, returns: ParamKind) -> number,
    call: (name: string, on_ref: FormId?, args: { ScriptValue }?) -> ScriptValue,
}

declare events: {
    subscribe: (kind: EventKind, subject: FormId?, form: FormId?) -> (),
    unsubscribe: (kind: EventKind, subject: FormId?, form: FormId?) -> (),
}

declare hooks: {
    register: (kind: HookKind) -> (),
}

declare ui: {
    show_message: (message: string) -> (),
}

declare globals: {
    get: (id: FormId) -> number,
    set: (id: FormId, value: number) -> (),
}

declare quests: {
    stage: (id: FormId) -> number,
    is_stage_done: (id: FormId, stage: number) -> boolean,
    is_running: (id: FormId) -> boolean,
    variable: (id: FormId, name: string) -> ScriptValue,
    set_stage: (id: FormId, stage: number) -> (),
    set_variable: (id: FormId, name: string, value: ScriptValue) -> (),
    start: (id: FormId) -> (),
    stop: (id: FormId) -> (),
}

declare actors: {
    get_av: (id: FormId, av: string) -> number,
    get_base_av: (id: FormId, av: string) -> number,
    is_dead: (id: FormId) -> boolean,
    level: (id: FormId) -> number,
    race: (id: FormId) -> FormId,
    is_female: (id: FormId) -> boolean,
    faction_rank: (id: FormId, faction: FormId) -> number?,
    equipped: (id: FormId) -> { FormId },
    in_combat: (id: FormId) -> boolean,
    combat_target: (id: FormId) -> FormId?,
    set_av: (id: FormId, av: string, value: number) -> (),
    mod_av: (id: FormId, av: string, delta: number) -> (),
    damage_av: (id: FormId, av: string, value: number) -> (),
    restore_av: (id: FormId, av: string, value: number) -> (),
    equip: (id: FormId, item: FormId, silent: boolean?) -> (),
    unequip: (id: FormId, item: FormId, silent: boolean?) -> (),
    kill: (id: FormId, killer: FormId?) -> (),
    start_combat: (id: FormId, target: FormId) -> (),
}

declare inventory: {
    count: (holder: FormId, item: FormId) -> number,
    items: (holder: FormId) -> { InventoryStack },
    add: (holder: FormId, item: FormId, count: number, silent: boolean?) -> (),
    remove: (holder: FormId, item: FormId, count: number, silent: boolean?) -> (),
}

declare forms: {
    resolve: (plugin: string, local_id: number) -> FormId,
    by_editor_id: (name: string) -> FormId?,
    value: (id: FormId) -> { form: FormId },
}

export type BlendMode = "add" | "multiply" | "override"

export type LayerSpec = {
    name: string,
    priority: number?,
    weight: number?,
    mode: BlendMode?,
}

export type Rgb = { r: number, g: number, b: number }
export type Vec3 = { x: number, y: number, z: number }
export type Quat = { x: number, y: number, z: number, w: number }
export type Transform = { translation: Vec3, rotation: Quat?, scale: number? }

export type PrecipitationKind = "none" | "rain" | "snow" | "ash" | "sandstorm" | "rad-storm"

export type PrecipitationSpec = {
    kind: PrecipitationKind,
    density: number?,
    speed: number?,
    tint: Rgb?,
}

export type WeatherLayerPatch = {
    sky_zenith: Rgb?,
    sky_horizon: Rgb?,
    sky_lower: Rgb?,
    sun_color: Rgb?,
    sun_direction: Vec3?,
    ambient_color: Rgb?,
    ambient_intensity: number?,
    directional_color: Rgb?,
    directional_intensity: number?,
    rtgi_tint: Rgb?,
    rtgi_bounce_multiplier: number?,
    fog_start: number?,
    fog_end: number?,
    fog_density: number?,
    fog_color: Rgb?,
    cloud_speed: number?,
    cloud_coverage: number?,
    cloud_opacity: number?,
    cloud_tint: Rgb?,
    wind_vector: Vec3?,
    wind_turbulence: number?,
    precipitation: PrecipitationSpec?,
}

export type WeatherState = {
    current_weather_id: FormId?,
    outgoing_weather_id: FormId?,
    transition: number,
    effective_wind: Vec3,
    effective_fog_start: number,
    effective_fog_end: number,
    effective_fog_density: number,
    effective_cloud_coverage: number,
    effective_precipitation: PrecipitationKind,
    is_interior: boolean,
    is_underwater: boolean,
}

export type BeamAnchor = Vec3 | { world: Vec3 } | { actor: FormId, bone: string }
export type VfxAnchor = Vec3 | { world: Vec3 } | { actor: FormId, bone: string, local_offset: Vec3? }

export type BeamSpec = {
    start: BeamAnchor,
    ["end"]: BeamAnchor,
    width: number,
    color: Rgb?,
    alpha: number?,
    sag: number?,
    segments: number?,
    emissive: boolean?,
}

export type LightKind = "point" | "spot"

export type LightSpec = {
    kind: LightKind?,
    anchor: VfxAnchor?,
    position: Vec3?,
    direction: Vec3?,
    color: Rgb?,
    intensity: number,
    radius: number,
    inner_angle: number?,
    outer_angle: number?,
    casts_shadows: boolean?,
    flicker_amplitude: number?,
    flicker_hz: number?,
}

export type ParticleEmitterSpec = {
    anchor: VfxAnchor?,
    position: Vec3?,
    velocity: Vec3?,
    spread_angle: number?,
    rate: number?,
    lifetime: number,
    size_start: number?,
    size_end: number?,
    color_start: Rgb?,
    color_end: Rgb?,
    alpha: number?,
    gravity: number?,
    texture: string?,
    burst_count: number?,
    additive: boolean?,
    emit_radius: number?,
}

export type DecalSpec = {
    position: Vec3,
    normal: Vec3,
    size: number,
    rotation: number?,
    color: Rgb?,
    alpha: number?,
    texture: string,
    lifetime_secs: number?,
}

export type PostProcessPatch = {
    vignette_intensity: number?,
    chromatic_aberration: number?,
    radial_blur_intensity: number?,
    grade_tint: Rgb?,
    saturation: number?,
    contrast: number?,
    night_vision_intensity: number?,
}

export type MeshInstanceSpec = {
    asset: string,
    transform: Transform,
    tint: Rgb?,
    visible: boolean?,
}

export type SoundSource = string | FormId | { asset: string } | { form: FormId }

export type MusicLayerSpec = {
    name: string,
    source: SoundSource,
    priority: number?,
    fade_secs: number?,
    loop_audio: boolean?,
    volume: number?,
}

-- API 0.2 only (nil when manifest declares api = "0.1")
declare mod_scope: {
    clear_layer: (name: string) -> (boolean?, HostError?),
    release_handle: (handle: OwnedHandle) -> (boolean?, HostError?),
    handle: (token: number, kind: HandleKind) -> OwnedHandle,
    token: (handle: OwnedHandle) -> number,
    kind: (handle: OwnedHandle) -> HandleKind,
}

declare weather: {
    set_layer: (spec: LayerSpec, patch: WeatherLayerPatch) -> (boolean?, HostError?),
    clear_layer: (name: string) -> (boolean?, HostError?),
    get_state: () -> (WeatherState?, HostError?),
    trigger_lightning: (pos: Vec3, intensity: number, color: Rgb) -> (boolean?, HostError?),
}

declare vfx: {
    draw_beam: (spec: BeamSpec) -> (boolean?, HostError?),
    set_rope: (handle: OwnedHandle?, spec: BeamSpec) -> (OwnedHandle?, HostError?),
    spawn_dynamic_light: (spec: LightSpec) -> (OwnedHandle?, HostError?),
    update_light: (handle: OwnedHandle, spec: LightSpec) -> (boolean?, HostError?),
    spawn_particle_emitter: (spec: ParticleEmitterSpec) -> (OwnedHandle?, HostError?),
    update_particle_emitter: (handle: OwnedHandle, spec: ParticleEmitterSpec) -> (boolean?, HostError?),
    burst_particles: (spec: ParticleEmitterSpec) -> (boolean?, HostError?),
    spawn_decal: (spec: DecalSpec) -> (OwnedHandle?, HostError?),
    set_post_process_layer: (spec: LayerSpec, patch: PostProcessPatch) -> (boolean?, HostError?),
    clear_post_process_layer: (name: string) -> (boolean?, HostError?),
    spawn_mesh_instance: (spec: MeshInstanceSpec) -> (OwnedHandle?, HostError?),
    update_mesh_instance: (handle: OwnedHandle, transform: Transform, visible: boolean) -> (boolean?, HostError?),
}

declare audio: {
    play_sound_2d: (source: SoundSource, volume: number?, pitch: number?) -> (OwnedHandle?, HostError?),
    play_sound_3d: (source: SoundSource, pos: Vec3, volume: number, pitch: number, min_dist: number, max_dist: number) -> (OwnedHandle?, HostError?),
    attach_sound_to_ref: (source: SoundSource, target: FormId, volume: number, pitch: number, min_dist: number, max_dist: number, loop_audio: boolean) -> (OwnedHandle?, HostError?),
    update_sound: (handle: OwnedHandle, volume: number, pitch: number, pos: Vec3?) -> (boolean?, HostError?),
    set_music_layer: (spec: MusicLayerSpec) -> (boolean?, HostError?),
    clear_music_layer: (name: string) -> (boolean?, HostError?),
    stop_sound: (handle: OwnedHandle) -> (boolean?, HostError?),
}
