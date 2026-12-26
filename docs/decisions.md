# Decisions

Since the prompt of 25 December 2026. Older ones are in `handoff/progress.md`, lines with "Ruling" and "OWNER". Each says what it costs if it is wrong.

## By the owner

| Date | Decision |
| :--- | :--- |
| 25 Dec | Only the 13 skills in `~/.claude/skills` are used; `animate` was installed at their word |
| 25 Dec | `icm-architect` (github.com/RinDig/icm-architect, commit 8bc2f56, MIT) is installed for all projects, into `~/.claude/skills/icm-architect`, at their word: "Read and install this. Might be applicable for our global." Read in full before; logged here before the install. It is the 14th skill, and for the director only: it shapes the papers, builders and reviewers keep to their 13 |
| 25 Dec | "No phone width anymore. This is a desktop app." It replaces "mobile and desktop widths" of the same day |
| 25 Dec | The best version of everything, whatever it takes (`handoff/briefs/standard.md`) |
| 25 Dec | Test sources may be on `main`; what a test run makes may not |
| 26 Dec | Build, review, correct, look again, done. "Nitpicky but not so much that a super slight nitpick is considered too", and still the best version. Measured before: random histories failed at 1 to 4 in 1,000 whatever was repaired, and the Overview had 24 commits after its "last checks". It replaces "every finding of any severity" (`handoff/briefs/step.md`, `review.md`) |
| 26 Dec | Models by the weight of the task; reviews go to the middle one, only the data core's to the strong one. The monitor runs at 185 Hz now, so speed is judged at 5.4 ms a frame |

## The generated design system

`ui-ux-pro-max`, asked for "gaming companion tracker dashboard" with density 7, motion 5 and variance 7, answers with a shop window for a game: 3D and hyperrealism, neon purple with rose, Russo One and Chakra Petch, sections from hero to call to action. It is in `design/design-system/wishtory/MASTER.md`.

| From it | Decision | Why |
| :--- | :--- | :--- |
| Look, colours, typefaces, sections | Not taken | The look is decided and built: each game has its own face, colour and corners, from the games themselves. One neon purple for all three would take away what tells them apart. And this is a tool, not a page that sells |
| Spring that overshoots, in lists | Not taken | It says itself that this looks careless on data |
| Outlines in the size of the content; no flashing for short waits | Taken, as the first table of the spec | |
| Errors with a way on, beside what they are about, and read out | Taken | |
| Room kept for what arrives later | Taken, and measured (`design/changes.md`) | |
| A box plot or violins for where 5★ landed | Not taken | Pity has at most 90 places, so every one can be drawn; the curve of the rates lies over it |
| Its check list: contrast, focus, reduced motion, no emoji as icons | Already in `.ux-profile.md` | |

If wrong: tokens and faces are in three style files.

## By the director

| Decision | Why | If wrong |
| :--- | :--- | :--- |
| The smallest window is 640 by 480, and what a phone would need is not built | The owner's word; half and quarter windows of a PC still have to work | A layout to add |
| Refresh shows its progress in its own place, not in a strip above the page | It pushed the page by 56 px twice; the answer belongs where the button is | One component |
| The Collection has a stage for the chosen item, from the start, on the newest 5★ | The games show it so, it is the proudest version of the page, and nothing moves when another one is chosen | One page |
| The Collection does not show what somebody does not own | It answers no question of the page and only sells pulls | A filter to add |
| Cloud backup stands on Import and export, not in Settings | It is one of the ways to keep a history safe; a person looks for it there. The plan said so, the page had moved it | A section to move |
| The first start also offers to restore a cloud backup | Somebody with a new PC has nothing else to do here | One link |
| No reveal after the first refresh of an account | Its 5★ are a year old | One condition |
| The reveal waits for the person; the plan had 2.5 s | People take pictures of it | One timer |
| A history that does not open can be put back with a button | Today the person renames files by hand | None: the old way stays possible |
| A deleted account can be put back from the message that tells of it | "It can be undone" is part of the standard | One button |
| The ten themes are chosen from swatches, not from a list of names | A colour is chosen by seeing it | One field |
| No drop of files onto the window | An import happens once or twice in a life; the button is enough | A command to add in the core |
| The system's "reduce motion" keeps short fades, the app's own switch turns off everything | Two different wishes | One rule in `base.css` |
| Work goes out in steps, one new builder each ([step.md](handoff/briefs/step.md)) | From `icm-architect`: load only what the step needs, end at a check. The core's builder went through 19 summaries on one task of 41 points and lost its rules in them; a page builder had to read about 40,000 tokens of papers first. For the foundation it is now 5,700 to 7,000 a step instead of 27,000 | More starts of builders, each reading the code again |

## What was taken from `icm-architect`, and what not

| From it | Decision | Why |
| :--- | :--- | :--- |
| Small steps with exact inputs and one check | Taken, but as rows in the task's page, not as numbered folders | The steps of this work do not repeat; folders would be scaffolding |
| An entry page that only points | Taken: `handoff/HANDOFF.md` has 36 lines. The old one still sent a reader to start four builders | It keeps its name instead of `AGENTS.md`, because the owner's prompts name it, and a file at the root would get into `main` |
| One home for each fact; nothing outdated beside what holds | Taken: `owner.md`, `finish.md`, `archive/` | |
| Its script that checks links | Taken, run from the skill's folder | Nothing to copy |
| One agent instead of several | Not taken | Independent reviews found faults in every part so far |
| Moving all papers into its folder tree | Not taken | Two running builders and the ledger hold these paths, and the papers end with this work |
| `viz.py`, the graph of the papers | Not used | Its page loads two scripts from the internet beside our papers |
| A system map of the code, for later changes | Open, after the merge | It would be written about code that still changes |
