function onInit() {
    nvforever.eventsV02.subscribe("terminal-choice");
    nvforever.eventsV02.subscribe("effect-tick");
    nvforever.eventsV02.subscribe("effect-end");

    nvforever.questsWorld.registerQuest({
        questKey: "q_bounty",
        title: "Goodsprings Bounty",
        description: "Inspect the bounty board.",
        priority: 60,
        active: true,
    });
    nvforever.questsWorld.setQuestStage("q_bounty", 10, "Started bounty.");
    nvforever.questsWorld.setQuestObjective(
        "q_bounty",
        1,
        "Check the terminal",
        { worldspace: 0xDA726, position: { x: -94500.0, y: 22400.0, z: 7300.0 } },
        "active"
    );
    nvforever.questsWorld.registerMapMarker({
        markerKey: "m_camp",
        worldspace: 0xDA726,
        position: { x: -94500.0, y: 22400.0, z: 7300.0 },
        name: "Mojave Bounty Camp",
        iconKind: 4,
        discovered: true,
        fastTravelEnabled: true,
    });

    nvforever.rpgEconomy.defineRecipe({
        recipeKey: "r_stim",
        name: "Bounty Stimpak",
        station: "workbench",
        ingredients: [{ item: 0x253B5, count: 2 }],
        output: { item: 0x15169, count: 1 },
        requiredSkill: { av: 39, level: 20 },
    });
    nvforever.rpgEconomy.registerVendor({
        npc: 0x104E83,
        stock: [{ item: 0x15169, count: 5 }],
        caps: 500,
        restockHours: 48.0,
    });
    nvforever.rpgEconomy.openBarter(0x104E83);
    nvforever.rpgEconomy.defineNote({
        noteKey: "n_brief",
        title: "Bounty Briefing",
        text: "Eliminate the target.",
        audioAsset: "assets/audio/brief.wav",
    });
    const term = nvforever.rpgEconomy.openTerminal({
        pageId: "root",
        title: "BOUNTY BOARD",
        header: "GOODSPRINGS",
        body: "Choose an option.",
        entries: [{ id: "accept", label: "Accept Contract", enabled: true }],
    });
    nvforever.rpgEconomy.closeTerminal(term);

    nvforever.statusEffects.defineEffect({
        effectKey: "e_overdrive",
        name: "Mojave Overdrive",
        category: "buff",
        tint: 0x44FF88FF,
        modifiers: [{ av: 17, delta: 15.0 }],
        tickIntervalSecs: 5.0,
    });
    nvforever.statusEffects.applyEffect(0x14, "e_overdrive", 60.0, 1.0);
    nvforever.statusEffects.clearEffect(0x14, "e_overdrive");
}

function onEventV02(kind, data) {
    if (kind === "terminal-choice") {
        nvforever.log.info("term:" + data.pageId + ":" + data.choiceId);
    } else if (kind === "effect-tick") {
        nvforever.log.info("tick:" + data.actor + ":" + data.effectKey);
    } else if (kind === "effect-end") {
        nvforever.log.info("end:" + data.actor + ":" + data.effectKey);
    }
}
