# stands in for Hyprland's socket, answers from KWin's facts
import json,os,socket,threading,time
from fake import go
d=os.environ["XDG_RUNTIME_DIR"]+"/hypr/kde"; os.makedirs(d)
def serve(name,f):
    s=socket.socket(socket.AF_UNIX); s.bind(d+"/"+name); s.listen()
    while True: threading.Thread(target=f,args=(s.accept()[0],),daemon=True).start()
def cmd(c):
    m=c.recv(65536).decode()
    a={"j/cursorpos":{"x":500,"y":420},"j/monitors":[{"name":"Virtual-0","x":0,"y":0,"width":1280,"height":800,"scale":1,"transform":0}],"j/activewindow":{"address":"0x1","class":"yad","tags":[]},"j/binds":[]}.get(m)
    if m.startswith("dispatch"): print("paste",go([29,47]),flush=True)
    c.sendall((json.dumps(a) if a is not None else "ok").encode()); c.close()
threading.Thread(target=serve,args=(".socket2.sock",lambda c:time.sleep(999)),daemon=True).start()
serve(".socket.sock",cmd)
