# Progress

The short status, and the only one; update it at every hand-back. Where everything else is: [HANDOFF.md](handoff/HANDOFF.md). Status on 26 December 2026, 19:10. How work goes since today: build, review, correct, look again, done ([step.md](handoff/briefs/step.md)). **One agent at a time** from now on; the review of the foundation's polish runs.

| Task | State | Where | What is left |
| :--- | :--- | :--- | :--- |
| Audit of the old app | done | `review/2026-12-22-full-review.md` | Its Status column at the end |
| **Design system, spec for every screen, motion and layout pass** | done | `design/spec.md`, `design/changes.md`, `decisions.md` | The code follows in the tasks below |
| Tooling: workflows, scripts, packaging (T1) | done | dev branch | The uninstaller keeps the pull history unless asked |
| **Interface foundation (U1)** | **in review** | `wt/ui` 034b2c7 | [polish-ui.md](handoff/briefs/polish-ui.md): jobs A and B are built, one review of both runs, then its corrections and the second look; all pages wait for it |
| **Data core (R1)** | partial | `wt/core` 6bfc633, clean | Job 0 done. Known and open: one lost and a few doubled pulls in made-up lists, for the correction round. Then A and B of [core-steps.md](handoff/briefs/core-steps.md), one review in two halves |
| **Overview (U3)** | **done** | `wt/overview` a490a00, also in `wt/ui` | Reviewed, eight findings corrected, looked at by the director on 26 December |
| Network, cloud, shell (R2) | partial | `wt/io` 4467cbe | One job in [io-3.md](handoff/briefs/io-3.md) after the core, one review |
| Backdrop (U2) | partial | `wt/scene` d25ffce | The second look: [look-scene.md](handoff/briefs/look-scene.md) |
| History and Collection (U4) | partial | `wt/history` 6b7d313 | Two jobs in [u4.md](handoff/briefs/u4.md), one review |
| Import, Accounts, Settings, About (U6) | partial | `wt/settings` 5e258ec | Two jobs in [u6.md](handoff/briefs/u6.md), one review |
| Insights (U5) | missing | `wt/insights` | Two jobs in [u5.md](handoff/briefs/u5.md), one review |
| Refresh and the 5★ reveal (U7) | missing | | One job in [u7.md](handoff/briefs/u7.md), one review |
| Tests of the whole app (T2) | missing | | `e2e/real.mjs` must not open the real history; the app on Windows |
| Documents for users (T3) | missing | | `using.md` still describes the old interface |
| An early look for the owner | missing | | The app with made-up data, once foundation, Overview and core are joined |
| Merge, one last review of the whole app, pictures | missing | | After all parts |

**The order, one after the other:** Overview (review, corrections, second look); foundation A, B, review; data core A, B, review; the three joined for the owner's early look; then History, Collection, Insights, Settings, Import, the network, the reveal, each with its review; the whole app at the end.
