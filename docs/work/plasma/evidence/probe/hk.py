import subprocess,sys,time,threading
def b(*a): return subprocess.run(["busctl","--user",*a],capture_output=True,text=True)
A=["org.kde.kglobalaccel","/kglobalaccel","org.kde.KGlobalAccel"]
i=["as","4","sdich","read","sdich","Translate to read"]
i4=["4","sdich","read","sdich","Translate to read"]
print("names",[l.split()[0] for l in b("list","--no-legend").stdout.splitlines() if "kglobal" in l])
r=b("call",*A,"doRegister","as",*i4); print("register",r.stdout,r.stderr)
key=0x10000000+0x44 # Meta+D
r=b("call",*A,"setShortcut","asaiu",*i4,"1",str(key),"6"); print("set",r.stdout,r.stderr)
r=b("call",*A,"globalShortcutAvailable","(ai)s","4",str(key),"0","0","0","other"); print("free for others",r.stdout,r.stderr)
m=subprocess.Popen(["busctl","--user","monitor","--match","type='signal',interface='org.kde.kglobalaccel.Component'"],stdout=open("mon.txt","w"),stderr=subprocess.DEVNULL)
time.sleep(1)
from fake import go
print("press",go([125,32])); time.sleep(1); m.kill()
print("signals",open("mon.txt").read().count("globalShortcutPressed"))
