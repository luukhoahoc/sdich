"""An app that is slow to copy: python late.py FOLDER

It answers the first Ctrl+C as the file `mode` in FOLDER says: `late` copies after three seconds, in
which the app hangs, and `never` does nothing. Every other Ctrl+C copies at once. The file `copied`
gets a line for every copy.
"""

import pathlib
import sys
import time
import tkinter

folder = pathlib.Path(sys.argv[1])
window = tkinter.Tk()
window.title("sdich-late")
window.geometry("500x300+80+80")
presses = 0


def copy(_):
    global presses
    presses += 1
    mode = (folder / "mode").read_text()
    if presses == 1 and mode == "never":
        return
    if presses == 1:
        time.sleep(3)
    text = "selected in the slow app" if presses == 1 else "copied by the user"
    window.clipboard_clear()
    window.clipboard_append(text)
    with (folder / "copied").open("a") as file:
        file.write(text + "\n")


window.bind("<Control-c>", copy)
window.mainloop()
