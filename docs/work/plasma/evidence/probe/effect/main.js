"use strict";
// Closes the popup of sdich on a click outside of it. The click itself goes on to the window below.
effects.mouseChanged.connect(function (p, o, b, ob, m, om) {
    if (b === ob) return;
    console.log("SDICHP mouse " + p.x + "," + p.y + " " + ob + "->" + b + " mods " + m);
    effects.stackingOrder.forEach(function (w) {
        if (w.windowClass.indexOf("sdich") < 0) return;
        var g = w.geometry;
        var out = p.x < g.x || p.y < g.y || p.x >= g.x + g.width || p.y >= g.y + g.height;
        if (out && b > ob) w.closeWindow();
    });
});
effects.windowClosed.connect(function (w) { console.log("SDICHP closed [" + w.windowClass + "]"); });
