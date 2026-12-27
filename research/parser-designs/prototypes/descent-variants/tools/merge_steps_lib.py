import numpy as np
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
