"use strict";

// Only an effect hears every mouse button. The click itself goes on to the window under the pointer.
effects.mouseChanged.connect((point, oldPoint, buttons, oldButtons) => {
    // A button went down when there is one now that was not there before.
    if ((buttons & ~oldButtons) === 0) {
        return;
    }
    for (const window of effects.stackingOrder) {
        // The windows of sdich that have a frame are of the class "sdich".
        if (window.windowClass !== "sdich-daemon sdich-daemon") {
            continue;
        }
        const area = window.geometry;
        if (point.x < area.x || point.x >= area.x + area.width
            || point.y < area.y || point.y >= area.y + area.height) {
            window.closeWindow();
        }
    }
});
