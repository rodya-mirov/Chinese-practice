# Chinese Practice

A desktop app for practising Chinese through short stories and conversation, built in Rust with Tauri. An iPhone/iPad version comes later.

## Getting acquainted

1. Read `docs/DESIGN.md`. It holds the design, the decisions made so far, the open questions and the workflow.
2. Look at GitHub for the current state of the work (commands below). Issues and milestones there are the source of truth for what is done and what is next. Don't record status in this file.
3. Check `git log` and the code itself. The design doc describes where the project is going, so much of it may not be built yet.

## GitHub

The repo is `rodya-mirov/Chinese-practice`, and it is **public**. Use the `gh` command-line tool.

`gh` is installed with Homebrew, which may not be on an agent shell's path. If `gh` isn't found, it isn't missing. Run this first:

```bash
export PATH="/opt/homebrew/bin:$PATH"
```

Check the connection with `gh auth status`. If it is signed out, ask the user to run `gh auth login`, which opens a browser.

```bash
gh issue view 5 --json number,title,state,milestone,labels,body,comments   # plain --comments omits the body
gh issue list --milestone "1: Hello world" --state all
gh api "repos/rodya-mirov/Chinese-practice/milestones?state=all" --jq '.[] | "\(.title): \(.open_issues) open, \(.closed_issues) closed"'
```

The user wants the agent to handle issue filing and upkeep.

## What the user means by

**"Do issue 5"**
1. Read the issue and its comments. Check whether it depends on another open issue, and say so if it does.
2. If it is labelled `design`, it needs a discussion, not code. Bring the user the questions with a recommendation for each. Once they decide, record the answers in `docs/DESIGN.md` and file the follow-up issues.
3. Otherwise, start a branch from an up-to-date `main` and do the work.
4. Check every "Done when" item by actually trying it. For anything visible, run the app and look.
5. Open a pull request with `Closes #5` in the description. Say which "Done when" items were checked and how. Leave merging to the user, unless they run `/handle-pr-and-issue`, which reviews, merges and closes.

**"Are we at milestone 2?"**, or any question about progress
1. List the issues of that milestone and the ones before it, open and closed.
2. Don't rely on closed issues alone. Compare the code and the running app with each "Done when" list and with the milestone's description.
3. Give a yes or no first, then what is missing. Don't close issues or milestones, or start the missing work, unless asked.

**"What's next?"**: the lowest-numbered milestone with open issues is the active one. Suggest an issue from it that nothing else blocks.

## Filing issues

- One issue is one sitting of work, with a "Done when" list of things that can be checked.
- Put it in a milestone, or label it `later` if it belongs to none.
- Only the active milestone gets detailed issues. Milestones 2 to 4 each open with a `design` issue, and the rest are filed after that discussion.

## Rules

- **Do all work in the main checkout**, not in a separate worktree or clone, even where a skill suggests one. The user runs the app from there, so a change made elsewhere isn't what they try out. Look at `git status`, the current branch, and whether the app or another session is using it first. If it is clean and nobody is using it, switch to the branch you need. Otherwise, say what is there and **ask before changing anything** to get it into the state you need. A reviewer that only reads can still have its own worktree. Before asking the user to try something, make sure that the main checkout is on the branch that has it.
- **Nothing personal goes in the repo, issues or pull requests.** That includes vocabulary databases, Anki exports, API keys, and the user's name or email. The one exception is commit history: the user's name and email are fine as the author of a commit. `.gitignore` covers the usual files, and local databases belong in `data/`.
- **Logic goes in Rust, in `crates/core`.** The interface only draws screens. `core` must not depend on Tauri.
- **Databases are swappable.** Open whichever file path is given, and never hardcode one.
- **Test spending goes in the user's real spending record, as test usage.** The spending page should show everything the key has spent. When testing with a real model, start the app with `CHINESE_PRACTICE_CONTEXT=test`. New code that calls a model outside the app records its cost too. If a test has to use a copy of the record, add its entries to the real one afterwards.
- **Never rename a saved field or stored name, or change what it means or its shape.** That goes for the chat files, the story options and the databases. Add a new one, with a new format number or migration, and convert the old one when it is read. A format is fixed as soon as any build has saved real data with it, merged or not, and the user often tries out unmerged branches. The steps are in `crates/core/saved/README.md`.
- **Samples and migrations in `crates/core/saved` are only added, never edited.** If a test fails because of one, the code is wrong, not the sample.
- **Simplified characters** throughout.
- **Keep `docs/DESIGN.md` current.** A change to the design updates it in the same pull request.
- **Open questions belong to the user.** Don't settle one listed in the design doc by writing code that assumes an answer.
