# Independent reading of MASTER_PROMPT section 4, compared with trace-cli. Shares no code with the app.
import random, subprocess, sys, json
cli = sys.argv[1]
def s24(b): v=int.from_bytes(b,"big"); return v-(1<<24) if v & 0x800000 else v
def run(p): return subprocess.run([cli,"decode",p.hex()],capture_output=True,text=True)
random.seed(19); good=bad=0
first=run(bytes.fromhex("D1072D0000E940000120000134A0FF721001770800000000000000001B")); print(first.stdout)
for n in range(400):
    b=bytearray([0xD1]+[random.choice([0,0x7f,0x80,0xff,random.randrange(256)]) for _ in range(27)])
    b.append((0x40-sum(b))%256)
    r=json.loads(run(bytes(b)).stdout)
    f=r.get("d1",r)
    want=dict(cameraId=b[1],panDeg=s24(b[2:5])/32768,tiltDeg=s24(b[5:8])/32768,rollDeg=s24(b[8:11])/32768,
      xMm=s24(b[11:14])/64,yMm=s24(b[14:17])/64,zMm=s24(b[17:20])/64,
      zoomRaw=int.from_bytes(b[20:23],"big"),focusRaw=int.from_bytes(b[23:26],"big"))
    assert all(f[k]==v for k,v in want.items()),(b.hex(),f,want); good+=1
    i=random.randrange(29); b[i]^=1<<random.randrange(8)
    c=run(bytes(b)); assert c.returncode!=0,(b.hex(),c.stdout); bad+=1
print(good,"valid packets equal,",bad,"packets with one flipped bit refused")
