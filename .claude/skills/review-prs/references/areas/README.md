# Area cards

A card tells a reviewer what an area promises, what reads its result, and which faults came back.
The review brief (#9750) matches the changed files with the **Paths** globs and prints the card of each area.

- **Match:** `**` crosses folders, `*` does not. The glob with the most characters that are not `*` wins.
  When two cards have the same glob, the brief prints the two cards. No match: "no card for this area".
- **Use:** a card is a list of questions, not evidence. Read the code. `AGENTS.md` and `docs/process/` are the law.
- **Who corrects a card:** each person or agent that finds a wrong line, in a PR. A card is a process file.
- **A PR that makes a card untrue changes the card in the same PR:** a moved path, a renamed function, a new law.
- **Add a fault** only when it happened two or more times. Give two or more numbers and one question.
- **Size:** at most 25 lines, each line at most 160 characters. Remove an old fault to add a new one.
