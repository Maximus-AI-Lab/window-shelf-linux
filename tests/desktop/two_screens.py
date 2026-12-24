"""two_screens.py <socket>: tells Xvnc, through its private socket, to have two monitors: 1280x800 and 1024x768 to its right."""
import socket, struct, sys
s = socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); s.settimeout(5)
def read(n):
    data = b''
    while len(data) < n: data += s.recv(n - len(data))
    return data
read(12); s.sendall(b'RFB 003.008\n'); read(read(1)[0]); s.sendall(b'\x01'); assert read(4) == b'\0' * 4
s.sendall(b'\x01'); read(20); read(struct.unpack('>I', read(4))[0])
s.sendall(struct.pack('>BxHii', 2, 2, 0, -308)); s.sendall(struct.pack('>BBHHHH', 3, 0, 0, 0, 8, 8))
screens = [(1, 0, 0, 1280, 800, 0), (2, 1280, 0, 1024, 768, 0)]
s.sendall(struct.pack('>BxHHBx', 251, 2304, 800, 2) + b''.join(struct.pack('>IHHHHI', *x) for x in screens)); s.recv(4096)
