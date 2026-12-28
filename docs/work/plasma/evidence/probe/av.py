import subprocess,time
def b(*a): return subprocess.run(["busctl","--user","call","org.kde.kglobalaccel","/kglobalaccel","org.kde.KGlobalAccel",*a],capture_output=True,text=True)
M={"Meta":0x10000000,"Alt":0x08000000,"Ctrl":0x04000000,"Shift":0x02000000}
print(b("allComponents").stdout)
for mods in (["Meta"],["Meta","Alt"],["Meta","Shift"],["Meta","Ctrl"],["Ctrl","Alt"]):
  for k in "DYTERSF":
    v=sum(M[m] for m in mods)+ord(k)
    r=b("globalShortcutsByKey","(ai)(i)","4",str(v),"0","0","0","0")
    o=r.stdout.strip() or r.stderr.strip()
    if '"' in o: print("+".join(mods+[k]),o[:220])
