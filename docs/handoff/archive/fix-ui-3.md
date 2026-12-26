# Interface foundation, fix round 3 (short)

The third look is `docs/handoff/review/u1-round2.md`: everything of round 2 is confirmed, the gate passes, and the pages may build on this. Eleven new findings are left, R1 to R11. Settle them in `D:/wishtory-wt/ui` (branch `wt/ui`, from 348f85c, port
1482). Change nothing a page calls. Each fix of behaviour gets a check that you have seen fail without it.

| No. | Decision |
| :--- | :--- |
| R1, R3 | In a dialog **one message stands at a time**: the one that came last. When it goes, the one before it comes back, and what is unread goes on in the corner when the dialog closes. The field somebody is in stays in view with its label and its words, also when those words appear. Check it at 490x480, 640x480 and 960x504 with a wrong value and several messages |
| R2 | As proposed, and `Switch` in forced colours in the same way: on and off can be told apart in every Windows contrast theme |
| R4, R11 | Focus is handed on only when it was there by keyboard, or when the place that had it is gone. A mouse click never moves it unseen |
| R5 | The chosen one in a group of radios, no links, nothing that cannot be used, and a mark with which a page can say otherwise. One line in the README |
| R6 | Say what happened. For the upgrade: "120 doubled pulls from a Paimon.moe file were removed", under it "Totals and pity may have changed. A safety copy is kept.", with the button as it is. Look at which warnings the core can send with a refresh and give each a title that names it |
| R7, R8, R10 | As proposed, R8 in `Switch` too, and the gallery is checked at 375 |
| R9 | Stays with the pages; it is in the brief of Accounts and Import now |

From the section "Unsure about" and "Outside this round": after the last message in a dialog is closed, focus goes back to the field the person was in, not to the whole dialog. The README says that accent text does not stand on the purple wash either. A
quoted file name stays in one piece where the window has the room (640x480 does), without changing the characters somebody may copy.

Then the full checks on the last commit, your own look at the dialog at the three low sizes and at one tall one, and `docs/handoff/reports/ui.md` brought up to date with a table of this round. Correct there what the reviewer found: the skills table says no word
stands three times, another row says "history" does. Commit after every step, do not push.
