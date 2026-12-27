"""merge_steps.py <steps.bin> <out prefix> <mode:n>...: the same steps with frequent neighbours merged into one, for `dispatch`.
pair:n  the n pairs that save most, each made of two original steps; bpe:n  n merges, each of two steps or merged steps.
Trained on the first half."""
import sys, numpy as np
src, out = sys.argv[1:3]
a0 = np.fromfile(src, dtype=np.uint8).astype(np.int32)
half = len(a0) // 2
base = int(a0.max()) + 1
def merge(a, x, y, z):
    """Replaces x y by z, from the left."""
    m = (a[:-1] == x) & (a[1:] == y)
    i = np.flatnonzero(m)
    if x == y and len(i):
        # runs: take every second one
        run = np.concatenate([[0], np.cumsum(np.diff(i) != 1)])
        first = np.concatenate([[True], np.diff(run) != 0])
        start = np.maximum.accumulate(np.where(first, np.arange(len(i)), 0))
        i = i[(np.arange(len(i)) - start) % 2 == 0]
    a = a.copy()
    a[i] = z
    keep = np.ones(len(a), bool)
    keep[i + 1] = False
    return a[keep]
for spec in sys.argv[3:]:
    mode, n = spec.split(':'); n = int(n)
    a, b = a0[:half], a0[half:]
    names = {}
    z = base
    for _ in range(n):
        k = a[:-1] * 256 + a[1:]
        if mode == 'pair':
            k = k[(a[:-1] < base) & (a[1:] < base)]
        c = np.bincount(k, minlength=65536)
        j = int(c.argmax())
        if c[j] < 100 or z >= 250: break
        x, y = j // 256, j % 256
        names[z] = (x, y)
        a, b = merge(a, x, y, z), merge(b, x, y, z)
        z += 1
    r = np.concatenate([a, b]).astype(np.uint8)
    # `dispatch` splits in the middle: make both parts the same length
    m = min(len(a), len(b))
    r = np.concatenate([a[:m], b[:m]]).astype(np.uint8)
    r.tofile(f'{out}.{mode}{n}.bin')
    print(f'{spec}: {len(names)} merged, {len(a0)/ (len(a)+len(b)):.3f} original steps per step; {len(b)} of {half} in the second half, kept {m}')
