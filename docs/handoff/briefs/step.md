# How work goes

The owner, on 26 December 2026: "a subagent does the work, the work gets done, a reviewer reviews it, says what the findings are, the subagent corrects the findings and a review does it again. I want it to be nitpicky but not so much that a super slight nitpick is considered too." And: "not so much that it tests its own tests and checks its own checks." **This page wins over every other page here.**

1. **Build.** One builder does one job and hands it back.
2. **Review.** One reviewer who did not build it names the findings that count ([review.md](review.md)).
3. **Correct.** The same builder corrects all of them, once.
4. **Look again.** The same reviewer looks at the corrections and at what they touched, and nowhere else.

Then it is done. If one correction is still wrong, the builder repairs that one and the director looks at it. There is no third review. **One exception:** where a pull can be lost, doubled or deleted, or a login key can leak, it goes on until that is gone.

## The builder

- **Test first, once:** for each behaviour that matters one test, seen to fail, then the code, seen to pass. That is all the proof it needs. No planted faults, no test of a test, no audit of your own order of work, no new measuring tool where a look or an existing check answers.
- While you work, run the checks of your part. **All checks and the build once**, at the end.
- Look at the result yourself, in the real windows people use. The audits (`hallmark`, `review-animations`, `interrupt-ui`, `fix-layout-shift`, `animation-performance`) are the reviewer's. **Each thing is checked by one side only.**
- Do the job on the page and no more. An idea for something better goes into the report as one line, and the director decides.
- When the job's last column holds, stop and hand back, even if you could still improve something.
- The report is one page: what changed and why, results of the last run, what is open, which skills you opened.

## The size

- It fits into one conversation. Papers under about 10,000 tokens; code comes on top.
- The page of a task has a table with its jobs. A builder is told the page and the job, and reads what stands in that row, [this-pc.md](this-pc.md), [standard.md](standard.md) and [skills.md](skills.md). **Nobody reads** the ledger, the whole plan, the whole spec or `archive/`.
- A builder whose conversation is summarized a second time stops at the next green commit and hands back what is left.

## Who gets which job

The owner, on 26 December: the strong model for complex tasks, the middle one at high effort for medium tasks and for reviews, the small one for searching. No model is named here, because this page is pushed; the director knows them.

| Strong | Middle, high effort | Small |
| :--- | :--- | :--- |
| Data core A and B, **and its review with the second look**; foundation B; History; Collection; Insights A; Import, cloud and a history that does not open; the network; the reveal | Foundation A; Insights B; Settings, Accounts, About; the tests of the whole app; the documents; **all other reviews and second looks** | Finding files, words and places; nothing that decides |

Corrections go to the builder who has the context, whatever its model.

## The director

- **One agent at a time**, builder or reviewer (the owner, 26 December). The next one starts when the one before has handed back. Meanwhile the director starts no heavy program either.
- A finding that does not meet the bar is struck out before the builder sees it.
- What nobody corrects goes on one list for the owner, `docs/review.md`, one line each.
