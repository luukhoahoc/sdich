var p = workspace.cursorPos, w = workspace.activeWindow, s = workspace.screenAt(p);
callDBus("org.sdich.Probe", "/sdich", "org.sdich.Probe", "Answer", JSON.stringify({x: p.x, y: p.y, id: w ? String(w.internalId) : null, cls: w ? String(w.resourceClass) : null, screen: {name: s.name, x: s.geometry.x, y: s.geometry.y, w: s.geometry.width, h: s.geometry.height, scale: s.devicePixelRatio}}));
