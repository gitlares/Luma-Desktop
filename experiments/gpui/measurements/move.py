# Run only on the isolated lab socket. The motion test changes the Notes window position.
import socket,struct,time,json,math,os
if not (os.environ.get('SWAYSOCK','').startswith('/tmp/tmp.') or '/.live/check/seat/' in os.environ.get('SWAYSOCK','')):
    sys.exit('Usa el socket de la sesión de pruebas aislada')
s=socket.socket(socket.AF_UNIX)
s.connect(os.environ['SWAYSOCK'])
def command(cmd):
    b=cmd.encode()
    s.sendall(b'i3-ipc'+struct.pack('=II',len(b),0)+b)
    header=s.recv(14,socket.MSG_WAITALL)
    n=struct.unpack_from('=I',header,6)[0]
    return json.loads(s.recv(n,socket.MSG_WAITALL))
start=time.monotonic()
count=0
for i in range(75*30):
    time.sleep(max(0,start+i/75-time.monotonic()))
    x=218+round(165*math.sin(2*math.pi*i/150))
    r=command(f'[app_id="^org[.]luma[.]Notes$"] move position {x} 115')
    if not r[0]['success']:raise RuntimeError(r)
    count+=1
print(count,"movement commands over",time.monotonic()-start,"seconds")
