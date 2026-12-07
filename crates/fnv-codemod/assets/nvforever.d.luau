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

-- API 0.2 only (nil when manifest declares api = "0.1")
declare mod_scope: {
    clear_layer: (name: string) -> (boolean?, HostError?),
    release_handle: (handle: OwnedHandle) -> (boolean?, HostError?),
    handle: (token: number, kind: HandleKind) -> OwnedHandle,
    token: (handle: OwnedHandle) -> number,
    kind: (handle: OwnedHandle) -> HandleKind,
}
