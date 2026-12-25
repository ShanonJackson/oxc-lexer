"""duty.py <share> <seconds>: keeps one CPU busy for the given share of the time."""
import sys, time
share, secs = float(sys.argv[1]), float(sys.argv[2])
end = time.time() + secs
buf = bytearray(8 << 20)
while time.time() < end:
    t = time.time()
    while time.time() - t < 0.02 * share:
        for i in range(0, len(buf), 65536):
            buf[i] = (buf[i] + 1) & 255
    time.sleep(0.02 * (1 - share) + 1e-4)
