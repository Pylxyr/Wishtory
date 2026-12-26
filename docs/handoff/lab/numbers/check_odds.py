"""The numbers of the core against a simulation written from the rules of the games, not from the code."""
import json, sys, os
if True: core = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "core.json"), encoding="utf-8"))
# base, with guarantee, hard, soft, chance that the first 5 star is the wanted one, chance after a lost one that it is
HK, HS, NA = "hk4e", "hkrpg", "nap"
RULES = {
    (HK, "character"): (0.006, 0.016, 90, 74, 0.55, 1.0), (HK, "weapon"): (0.007, 0.0185, 80, 63, 0.375, 0.5),
    (HK, "standard"): (0.006, 0.016, 90, 74, 1, 1), (HK, "chronicled"): (0.006, 0.016, 90, 74, 1, 1),
    (HS, "character"): (0.006, 0.016, 90, 74, 0.5, 1.0), (HS, "weapon"): (0.008, 0.0187, 80, 66, 0.75, 1.0),
    (HS, "standard"): (0.006, 0.016, 90, 74, 1, 1), (HS, "collab"): (0.006, 0.016, 90, 74, 0.5, 1.0),
    (HS, "collab_weapon"): (0.008, 0.0187, 80, 66, 0.75, 1.0), (HS, "beginner"): (0.006, None, 50, None, 1, 1),
    (NA, "character"): (0.006, 0.016, 90, 74, 0.5, 1.0), (NA, "weapon"): (0.010, 0.020, 80, 65, 0.75, 1.0),
    (NA, "standard"): (0.006, 0.016, 90, 74, 1, 1), (NA, "bangboo"): (0.010, 0.020, 80, 65, 1, 1),
    (NA, "rescreening"): (0.006, 0.016, 90, 74, 1, 1), (NA, "reverberation"): (0.010, 0.020, 80, 65, 1, 1),
}
def rates(base, overall, hard, soft):
    def mean(r):
        alive, total = 1.0, 0.0
        for n, p in enumerate(r, 1):
            total += n * alive * p; alive *= 1 - p
        return total
    def curve(step): return [1.0 if n == hard else min(1.0, base + (max(0, n - soft + 1) * step if soft else 0)) for n in range(1, hard + 1)]
    if not soft: return curve(0)
    lo, hi = 0.0, 1.0
    for _ in range(80):
        mid = (lo + hi) / 2
        if mean(curve(mid)) > 1 / overall: lo = mid
        else: hi = mid
    return curve(lo)

def plan(r, hard, first, after, copies, pity, sure):
    """Pull by pull: where the counter stands, whether the next one is owed, how many are had."""
    state = {(pity, sure, 0): 1.0}; done = 0.0; cdf = [0.0]
    while state:
        nxt = {}
        for (at, owed, had), w in state.items():
            p = r[at]
            if p < 1: k = (at + 1, owed, had); nxt[k] = nxt.get(k, 0) + w * (1 - p)
            # `owed` False: nothing is promised. True: a lost one came before. 2: the path is full, so it is certain.
            win = 1.0 if owed == 2 else after if owed else first
            if had + 1 == copies: done += w * p * win
            else: k = (0, False, had + 1); nxt[k] = nxt.get(k, 0) + w * p * win
            if win < 1: k = (0, 2, had); nxt[k] = nxt.get(k, 0) + w * p * (1 - win)
        state = nxt; cdf.append(done)
    return cdf
def counts(r, t_max, wanted):
    """The chances of every number of 5 stars after t pulls."""
    top = t_max // 25 + 10; state = [[0.0] * len(r) for _ in range(top)]; state[0][0] = 1.0; out = {}
    for t in range(1, t_max + 1):
        new = []
        for had in range(top):
            row = state[had]; five = 0.0
            if had: five = sum(w * p for w, p in zip(state[had - 1], r))
            new.append([five] + [w * (1 - p) for w, p in zip(row, r)][:-1])
        state = new
        if t in wanted: out[t] = [sum(row) for row in state]
    return out
if __name__ == "__main__":
    worst = {"rates": 0, "plan": 0, "luck": 0, "expected": 0}
    for entry in core:
        key = (entry["game"], entry["pool"]); base, overall, hard, soft, first, after = RULES[key]
        r = rates(base, overall, hard, soft)
        assert len(r) == len(entry["rates"]) and entry["hard"] == hard and entry["soft"] == soft, key
        worst["rates"] = max(worst["rates"], max(abs(a - b) for a, b in zip(r, entry["rates"])))
        for p in entry["plans"]:
            if p["pity"] >= hard: continue
            mine = plan(r, hard, first, after, p["copies"], p["pity"], p["sure"]); cdf = p["cdf"]
            if len(mine) != len(cdf): print("LENGTH", key, p["copies"], p["pity"], p["sure"], len(mine) - 1, len(cdf) - 1)
            d = max(abs(a - b) for a, b in zip(mine, cdf)); worst["plan"] = max(worst["plan"], d)
            if d > 1e-9: print("PLAN", key, p["copies"], p["pity"], p["sure"], d)
        lucks = [l for l in entry["lucks"] if l["pulls"] <= 1000]
        dist = counts(r, 1000, {l["pulls"] for l in lucks})
        for l in lucks:
            c = dist[l["pulls"]]; assert abs(sum(c) - 1) < 1e-9
            mine = sum(c[:l["fives"]]) + c[l["fives"]] / 2; mean = sum(i * w for i, w in enumerate(c))
            worst["luck"] = max(worst["luck"], abs(mine - l["percentile"])); worst["expected"] = max(worst["expected"], abs(mean - l["expected"]))
        print(key, "step", round(entry["rates"][soft - 1] - entry["rates"][0], 5) if soft else None, "half have one within", next(i for i, v in enumerate(entry["plans"][0]["cdf"]) if v >= .5), "always within", len(entry["plans"][0]["cdf"]) - 1, "luck 5 in 300:", round(entry["lucks"][4]["percentile"], 3))
    print(worst, "over", len(core), "pools")
