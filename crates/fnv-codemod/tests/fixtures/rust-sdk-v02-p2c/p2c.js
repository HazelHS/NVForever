// Phase 2C 3-way parity QuickJS fixture matching rust-sdk-v02-p2c exactly.
nvforever.eventsV02.subscribe("custom-activate");

const fac = nvforever.content.defineFaction({
  key: "parity_rangers",
  name: "Parity Rangers",
  hidden: false,
  relations: [{ other: 0x0001b2a4, disposition: "ally" }],
});

const rifle = nvforever.content.defineWeapon({
  key: "parity_plasma",
  cloneFrom: 0x00004344,
  name: "Parity Plasma Carbine",
  model: "assets/beacon.glb",
  damage: 48.0,
  fireRate: 3.5,
  spread: 0.5,
  clipSize: 24,
  value: 900,
  weight: 6.5,
});

const npc = nvforever.content.defineNpc({
  key: "parity_companion",
  cloneFrom: 0x00104c51,
  name: "Scout Vera",
  female: true,
  level: 12,
  health: 260.0,
  factions: [{ faction: fac.formId, rank: 1 }],
  inventory: [{ item: rifle.formId, count: 1, equip: true }],
});

const beacon = nvforever.content.defineWorldObject({
  key: "parity_beacon",
  kind: "activator",
  name: "Camp Supply Beacon",
  model: "assets/beacon.glb",
  lightRadius: 320.0,
  lightColor: 0xffaa44,
});

const spawnedNpc = nvforever.content.spawnWorldRef({
  base: npc.formId,
  position: { x: 100.0, y: 200.0, z: 10.0 },
  rotation: { x: 0.0, y: 0.0, z: 0.0 },
  scale: 1.0,
});

const spawnedBeacon = nvforever.content.spawnWorldRef({
  base: beacon.formId,
  position: { x: 160.0, y: 200.0, z: 10.0 },
  rotation: { x: 0.0, y: 0.0, z: 0.0 },
  scale: 1.0,
});

nvforever.content.injectLeveledItem(0x00020001, rifle.formId, 5, 1);

nvforever.content.patchFormLayer(
  0x00004344,
  { name: "balance-pass", priority: 10, weight: 1.0, mode: "override" },
  { damage: 55.0, model: "assets/beacon.glb" },
);

nvforever.aiPatrols.setCompanion(spawnedNpc.refId, true);
nvforever.aiPatrols.orderPatrol(
  spawnedNpc.refId,
  [
    { x: 100.0, y: 200.0, z: 10.0 },
    { x: 300.0, y: 200.0, z: 10.0 },
  ],
  true,
  "jog",
  2.0,
);

nvforever.dialogueAudio.registerDialogueRoot(
  { actorRef: spawnedNpc.refId },
  "root",
  "Perimeter is clear, Courier.",
  [
    { id: "speech_join", text: "Join my squad.", check: { kind: "skill", av: 43, threshold: 50 }, goodbye: false },
    { id: "caps_supply", text: "Share your spare cells.", check: { kind: "caps", amount: 200 }, goodbye: false },
    { id: "bye", text: "Stay sharp.", goodbye: true },
  ],
);

nvforever.dialogueAudio.registerActivatorPrompt(
  { worldRef: spawnedBeacon.refId },
  "Camp Supply Beacon",
  "Tune Beacon",
);

nvforever.dialogueAudio.sayLine(spawnedNpc.refId, "Systems online.", "assets/vera_hello.wav", 2.5);

function onDialogueChoice(ev) {
  if (ev.choiceId === "speech_join" && ev.checkPassed) {
    return {
      nextNodeId: "joined",
      text: "You've got a deal, Courier.",
      choices: [{ id: "bye", text: "Let's move.", goodbye: true }],
      close: false,
      audioAsset: "assets/vera_hello.wav",
      durationSecs: 2.0,
    };
  }
  return {
    nextNodeId: "end",
    text: "Not right now.",
    choices: [],
    close: true,
    durationSecs: 1.5,
  };
}
