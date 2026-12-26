"""Histories that begin in the middle: what the app's record of 50/50 and its average say against the truth."""
import random
from check_odds import rates
random.seed(3)
def history(r, first, n):
    """(is five, featured) of n pulls after a warm-up."""
    out, at, owed = [], 0, False
    for i in range(n + 400):
        five = random.random() < r[at]; at += 1; won = None
        if five:
            won = owed or random.random() < first; owed = not won; at = 0
        if i >= 400: out.append((five, won))
    return out
def record(pulls, fixed):
    wins = losses = 0; before = None; pity = 0; known = False; total = count = 0
    for five, won in pulls:
        pity += 1
        if not five: continue
        if won and before is False: wins += 1
        if not won and (before is False or not fixed): losses += 1     # a lost one says that nothing was owed before
        before = not won
        if known: total += pity; count += 1
        known = True; pity = 0
    return wins, losses, total, count
for name, r, first in [("character 50%", rates(0.006, 0.016, 90, 74), .5), ("character 55%", rates(0.006, 0.016, 90, 74), .55), ("weapon 75%", rates(0.008, 0.0187, 80, 66), .75)]:
    for n in (100, 200, 400, 1000):
        rows = [history(r, first, n) for _ in range(12000)]
        for fixed in (False, True):
            w = l = 0; shares = []; avgs = []
            for h in rows:
                a, b, t, c = record(h, fixed); w += a; l += b
                if a + b: shares.append(a / (a + b))
                if c: avgs.append(t / c)
            if not fixed: print(f"{name} {n} pulls: wins of all tosses, everybody together {w/(w+l):.3f}; the average person reads {sum(shares)/len(shares):.3f}; average pulls per 5 star the average person reads {sum(avgs)/len(avgs):.1f}", end="")
            else: print(f"; first unknown one left out: {w/(w+l):.3f} / {sum(shares)/len(shares):.3f}")
