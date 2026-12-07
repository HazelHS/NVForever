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
    | "vehicle";

  export interface OwnedHandle {
    readonly __brand: "nvforever.OwnedHandle";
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
  }
}

declare const nvforever: NVForever.Api;

// Optional lifecycle callbacks implemented by the mod script on globalThis:
declare function onInit(): void;
declare function onEvent(kind: NVForever.EventKind, data: Record<string, unknown>): void;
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
