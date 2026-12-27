import os,socket,struct
s=socket.socket(socket.AF_UNIX); s.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"],os.environ["WAYLAND_DISPLAY"]))
s.sendall(struct.pack("<IHHI",1,1,12,2)+struct.pack("<IHHI",1,0,12,3))
b=b""; out=[]
while True:
    b+=s.recv(65536)
    done=False
    while len(b)>=8:
        o,w=struct.unpack("<II",b[:8]); n=w>>16; op=w&0xffff
        if len(b)<n: break
        m=b[8:n]; b=b[n:]
        if o==2 and op==0:
            l=struct.unpack("<I",m[4:8])[0]; name=m[8:8+l-1].decode(); v=struct.unpack("<I",m[-4:])[0]; out.append(f"{name} {v}")
        if o==3: done=True
    if done: break
print("\n".join(sorted(out)))
