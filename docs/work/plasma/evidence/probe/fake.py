# paste.py KEY...: presses the keys together through org_kde_kwin_fake_input
import os,socket,struct,sys,time
def go(keys):
    s=socket.socket(socket.AF_UNIX); s.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"],os.environ["WAYLAND_DISPLAY"]))
    s.sendall(struct.pack("<IHHI",1,1,12,2)+struct.pack("<IHHI",1,0,12,3)); b=b""; reg=None; done=False
    while not done:
        b+=s.recv(65536)
        while len(b)>=8:
            o,w=struct.unpack("<II",b[:8]); n=w>>16; op=w&0xffff
            if len(b)<n: break
            m=b[8:n]; b=b[n:]
            if o==2 and op==0:
                l=struct.unpack("<I",m[4:8])[0]
                if m[8:8+l-1]==b"org_kde_kwin_fake_input": reg=struct.unpack("<I",m[:4])[0]
            if o==3: done=True
    if reg is None: print("fake input is hidden"); return False
    st=lambda t:(lambda r:struct.pack("<I",len(r))+r+b"\0"*(-len(r)%4))(t.encode()+b"\0")
    msg=lambda o,op,p:struct.pack("<IHH",o,op,8+len(p))+p
    s.sendall(msg(2,0,struct.pack("<I",reg)+st("org_kde_kwin_fake_input")+struct.pack("<II",4,4)))
    s.sendall(msg(4,0,st("sdich")+st("paste the translation")))
    for k in keys: s.sendall(msg(4,10,struct.pack("<II",k,1)))
    for k in reversed(keys): s.sendall(msg(4,10,struct.pack("<II",k,0)))
    s.sendall(struct.pack("<IHHI",1,0,12,5)); s.settimeout(2)
    r=s.recv(4096); o,w=struct.unpack("<II",r[:8])
    return o!=1 or r
if __name__=="__main__": print("keys",go([int(k) for k in sys.argv[1:]]))
