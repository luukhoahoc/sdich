// Runs in KWin. sdich writes NUMBER, ADDRESS and PATH above.
const pointer = workspace.cursorPos;
const window = workspace.activeWindow;
const screen = workspace.screenAt(pointer) || workspace.activeScreen;
callDBus(ADDRESS, PATH, "org.sdich.Desktop", "Answer", JSON.stringify({
    number: NUMBER,
    x: pointer.x,
    y: pointer.y,
    screen: {
        name: screen.name,
        x: screen.geometry.x,
        y: screen.geometry.y,
        width: screen.geometry.width,
        height: screen.geometry.height,
    },
    window: window ? { id: String(window.internalId), class: String(window.resourceClass) } : null,
}));
