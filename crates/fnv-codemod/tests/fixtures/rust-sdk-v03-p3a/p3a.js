function onInit() {
  const status = nvf.coopNet.getLobbyStatus();
  nvf.log.info(`lobby:connected=${status.connected}:host=${status.isHost}`);

  nvf.eventsV03.subscribe("net-message");
  nvf.eventsV03.subscribe("replicated-state-changed");
  nvf.eventsV03.subscribe("replicated-entity-updated");
  nvf.eventsV03.subscribe("peer-joined");
  nvf.eventsV03.subscribe("peer-left");

  nvf.coopNet.sendToPeer(1, "chat", "hello-peer", true);
  nvf.coopNet.sendToHost("ping", "hi-host", false);
  nvf.coopNet.broadcast("world", "sync-all", true);

  nvf.coopNet.setReplicatedState("weather", "preset", "radstorm");
  nvf.coopNet.setReplicatedState("quest", "stage", "20");
  nvf.coopNet.deleteReplicatedState("quest", "stage");

  const handle = nvf.coopNet.registerReplicatedEntity({
    entityKey: "buggy-alpha",
    kind: "vehicle",
    pos: { x: 10, y: 20, z: 30 },
    rot: { x: 0, y: 0, z: 0, w: 1 },
    vel: { x: 5, y: 0, z: 0 },
    meta: "mk1",
  });

  nvf.coopNet.updateReplicatedEntity(
    handle,
    { x: 15, y: 25, z: 30 },
    { x: 0, y: 0, z: 0, w: 1 },
    { x: 6, y: 0, z: 0 },
    "mk2",
  );
  nvf.coopNet.removeReplicatedEntity(handle);
}

function onEventV03(ev) {
  if (ev.kind === "net-message") {
    nvf.log.info(`ev3:net:peer=${ev.senderPeer}:ch=${ev.channel}:len=${ev.payload.length}:rel=${ev.reliable}`);
  } else if (ev.kind === "replicated-state-changed") {
    nvf.log.info(`ev3:state:${ev.tableKey}.${ev.entryKey}:has=${ev.value !== null}`);
  } else if (ev.kind === "replicated-entity-updated") {
    nvf.log.info(`ev3:entity:${ev.entityKey}:removed=${ev.removed}`);
  } else if (ev.kind === "peer-joined") {
    nvf.log.info(`ev3:join:${ev.peer.peerId}:${ev.peer.name}`);
  } else if (ev.kind === "peer-left") {
    nvf.log.info(`ev3:left:${ev.peerId}`);
  }
}
