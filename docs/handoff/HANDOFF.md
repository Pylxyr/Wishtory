# Wishtory rework: where everything is

The big rework of Wishtory, a desktop app that keeps the pull history of Genshin Impact, Honkai: Star Rail and Zenless Zone Zero. What leaves this folder is a finished app on its working branches, ready for the owner's review. This page only points; it holds nothing itself.

**Before anything else: the owner's real pull history is on this PC.** Never start the app from these branches without reading [this-pc.md](briefs/this-pc.md).

## Go where the question is

| You want to know | Open |
| :--- | :--- |
| What is done, running, next | [progress.md](../progress.md) |
| What the owner wants and forbids | [owner.md](owner.md) |
| What was decided and why | [decisions.md](../decisions.md); older ones: lines with "Ruling" and "OWNER" in the [ledger](progress.md) |
| How a screen looks and behaves | [spec.md](../design/spec.md), one section per screen |
| What the types between core and interface mean | [contract.md](reports/contract.md) |
| How parts are joined, and what comes at the end | [finish.md](finish.md) |

## Go where the work is

| You are about to | Open | It ends when |
| :--- | :--- | :--- |
| go on after a break | the last ten lines of the [ledger](progress.md), then `git log` and `git status` of each folder in `D:/wishtory-wt` | you know who runs and what is open |
| give work to a builder | [step.md](briefs/step.md), then the task's page in `briefs/` | the job's last column holds |
| have work reviewed | [review.md](briefs/review.md) | the corrections were looked at once |

## The shelves

| Folder | What is in it |
| :--- | :--- |
| `briefs/` | Rules for every builder (`this-pc`, `standard`, `skills`, `step`, `page-common`) and one page per task still to do |
| `reports/` | What each builder did and proved |
| `review/` | The independent reviews |
| `lab/`, `model/`, `pending/` | The test bench of the data core, the working model of the Overview, a test that waits for the merge |
| `archive/` | Done or replaced. Nothing there is in force |

The app itself: design in `docs/superpowers/specs/`, plan in `docs/superpowers/plans/`, profile for interface work in `.ux-profile.md`.
