# Generates beat.mid, the test fixture used by lib-midi tests.
# Usage: python3 make_beat.py beat.mid
import struct,sys
def vlq(n):
    b=[n&0x7f]; n>>=7
    while n: b.insert(0,(n&0x7f)|0x80); n>>=7
    return bytes(b)
def track(events):
    data=b''.join(vlq(d)+e for d,e in events)+b'\x00\xff\x2f\x00'
    return b'MTrk'+struct.pack('>I',len(data))+data
tpq=480
# tempo 100bpm
t0=[(0,b'\xff\x51\x03'+(600000).to_bytes(3,'big'))]
ev=[]
# 8 bars of rock beat in 8ths: hats every 8th, kick 1&3, snare 2&4
last=0
notes=[]
for bar in range(8):
    for e in range(8):
        t=(bar*8+e)*tpq//2
        notes.append((t,42))
        if e in (0,4): notes.append((t,36))
        if e in (2,6): notes.append((t,38))
evs=[]
for t,n in notes:
    evs.append((t,bytes([0x99,n,100]))); evs.append((t+60,bytes([0x89,n,0])))
evs.sort(key=lambda x:x[0])
out=[];cur=0
for t,e in evs: out.append((t-cur,e)); cur=t
hdr=b'MThd'+struct.pack('>IHHH',6,1,2,tpq)
open(sys.argv[1],'wb').write(hdr+track(t0)+track(out))
