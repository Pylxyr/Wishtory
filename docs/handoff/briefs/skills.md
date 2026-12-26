# Skills: these 13 and no others

The owner reinstalled all skills on 25 December 2026 and asked for exactly these. **This page wins over every other page in this folder**: where a brief, a plan, a review or `.ux-profile.md` names another skill, leave that step out. Load no other skill, also not one that the Skill tool offers. Install and remove none.

Read each one from `C:/Users/Pylxyr/.claude/skills/<name>/SKILL.md` at the moment its subject comes up. Some are marked for a person's command, and the owner's request is that command. What each does, and where it does not fit this app, is in `D:/Wishtory/docs/skills-review.md`; its table of conflicts holds.

| When | Skill |
| :--- | :--- |
| Any behaviour, new or repaired | `tdd`: the failing test first, and both runs in the report |
| A requirement is unclear, or a central type is chosen | `principle-foundational-thinking` |
| Before you call something done | `principle-prove-it-works`: the real output goes into the report |
| Any `.ts` file and the script of a `.svelte` file | `typescript-best-practices` |
| What a screen shows, and what it leaves out | `principle-experience-first` |
| A question on layout, forms, tables, charts, accessibility | `ui-ux-pro-max`, one narrow search: `python C:/Users/Pylxyr/.claude/skills/ui-ux-pro-max/scripts/search.py "<2 to 5 words>" --domain ux` or `--stack svelte` |
| Something new that moves | `animate`, with its `RECIPES.md` |
| **Reviewer:** everything that moves | `review-animations`, `interrupt-ui`; `animation-performance` for scroll and for work in every frame |
| **Reviewer:** every page | `fix-layout-shift`, with the project's Playwright and Edge, at 960 by 1008 and 1440 by 900; videos in `e2e/out/`. Not at a phone's width: the owner decided on 25 December that this is a desktop app |
| Polish of parts people press | `emil-design-eng` |
| **Reviewer:** a finished page | `hallmark`, only its `audit`: `node C:/Users/Pylxyr/.claude/skills/hallmark/scripts/sloplint.mjs <files> --scope app`, then its judged gates on your own pictures. It changes nothing |

## Knowing the name is not using the skill

- **Open the file, whole.** One you know by name, or from the summary in `docs/skills-review.md`, does not count as read. Cut no lines and stop at no line number.
- **Open it again** when your conversation was summarized since you last read it and its subject comes up. A summary keeps the name and loses the rules. The three principles and `tdd` are one page each: read those four again after every summary. Better is no summary at all: see [step.md](step.md).
- **Every builder:** `tdd`, `principle-prove-it-works`, `principle-foundational-thinking`. **Whoever writes TypeScript or Svelte:** also `typescript-best-practices`. **Whoever builds a screen:** also `principle-experience-first`, `emil-design-eng`, and `animate` for something new that moves. The audits are the reviewer's; one side checks, not both.
- **The report has one line "Skills opened"** with the ones you read and when.

The look of the app is decided (`docs/design/spec.md`). A skill helps to carry it out and does not choose another one. Where a skill wants to start agents, install something or write outside the project, leave that step out and say so.
