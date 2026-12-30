// Runs in each page before the page's own scripts.
//
// The pages read the game's data by a table that says how often, 10 or 30
// times a second. The state of free roam is missing in it, so it is read in
// every frame. On a server it is another each time, and the map then works
// out the row of every player and every point again. Here it gets its place
// in the table, and a change in what the page does not show is none.
(() => {
    const STATE = "ModelUIFreeRoamState";

    // Only the driving screen shows any of these, in the signs over the
    // points of the world and on the small map.
    const unseen = new Set([
        "poi",
        "distance",
        "air_distance",
        "total_distance",
        "current_point_index",
        "pos",
        "screen_position_x",
        "screen_position_y",
        "screen_position_y0",
        "state_end_time",
    ]);

    const differs = (current, incoming) => {
        if (current === incoming) return false;
        if (!current || !incoming) return true;
        if (typeof current !== "object" || typeof incoming !== "object") return true;
        if (Array.isArray(incoming) && current.length !== incoming.length) return true;
        return Object.keys(incoming).some(
            (key) => !unseen.has(key) && differs(current[key], incoming[key]),
        );
    };

    const improve = (ui) => {
        // its signs move with every frame
        if (location.pathname.endsWith("/hud.html")) return;
        // a version of the game that has it keeps its own
        if (!ui.modelReadSchedule || ui.modelReadSchedule[STATE]) return;
        if (typeof ui.modelChanged !== "function") return;
        ui.modelReadSchedule[STATE] = { intervalMs: 100, cost: 10 };
        const own = ui.modelChanged;
        ui.modelChanged = (current, incoming) =>
            current === window[STATE] ? differs(current, incoming) : own.call(ui, current, incoming);
    };

    // The page's script puts its class there before it reads anything.
    Object.defineProperty(window, "ksUI", {
        configurable: true,
        enumerable: true,
        get: () => undefined,
        set: (ui) => {
            Object.defineProperty(window, "ksUI", {
                configurable: true,
                enumerable: true,
                writable: true,
                value: ui,
            });
            improve(ui);
        },
    });
})();
