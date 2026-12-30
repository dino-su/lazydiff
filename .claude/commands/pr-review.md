---
description: Code review a pull request
---

Provide a code review for the given pull request.

**Agent assumptions (applies to all agents and subagents):**
- Do not test tools or make exploratory calls. Make sure this is clear to every subagent that is launched.

To do this, follow these steps precisely:

1. Run `gh pr view <PR> --json state,isDraft`. If the pull request is closed or a draft, stop.

2. Launch a sonnet agent to view the pull request and return a summary of the changes

3. Launch 3 agents in parallel to independently review the changes. Each agent should return the list of issues, where each issue includes a description and the reason it was flagged (e.g. "bug", "CLAUDE.md adherence", "spec", "checklist"). The agents should do the following:

   Agent 1: Opus bug agent (parallel subagent with agent 2)
   Scan for obvious bugs. Focus only on the diff itself without reading extra context. Flag only significant bugs; ignore nitpicks and likely false positives. Do not flag issues that you cannot validate without looking at context outside of the git diff.

   Agent 2: Opus bug agent (parallel subagent with agent 1)
   Look for problems that exist in the introduced code. This could be security issues, incorrect logic, etc. Read the surrounding code and the feature files in `docs/spec/` for the area, but only look for issues that fall within the changed code.

   Agent 3: Checklist sonnet agent
   Read `CLAUDE.md`, `docs/ubiquitous-language.md`, and the feature files in `docs/spec/` for the area. Check the changes against each item of this checklist:
   - Does the change break a rule in `CLAUDE.md`? Quote the exact rule.
   - Does the change make the behavior differ from a rule or a scenario in `docs/spec/`, without an update to that feature file? Quote the rule or the scenario.
   - Does the change leave a scratchpad comment that should be removed? A good comment is written for the next reader, and it gives the reason that the code cannot give by itself.
   - Does the change keep the ubiquitous language? A thing has one name across the code, the specs, and the screen. Flag a second name for a thing that has one, and a word that `docs/ubiquitous-language.md` says to avoid.

   Flag only high-signal issues. A high-signal issue is one of these:
   - The code will fail to compile or parse (syntax errors, type errors, missing imports, unresolved references)
   - The code will definitely produce wrong results regardless of inputs (clear logic errors)
   - Clear, unambiguous violations of CLAUDE.md or a spec where you can quote the exact rule being broken
   - A clear answer "yes" to an item of the checklist of agent 3

   Do NOT flag:
   - Code style or quality concerns, unless the checklist of agent 3 asks for them
   - Potential issues that depend on specific inputs or state
   - Subjective suggestions or improvements

   If you are not certain an issue is real, do not flag it. False positives erode trust and waste reviewer time.

   In addition to the above, each subagent should be told the PR title and description. This will help provide context regarding the author's intent.

4. For each issue found in step 3, launch parallel subagents to validate the issue. These subagents should get the PR title and description along with a description of the issue. The agent's job is to review the issue to validate that the stated issue is truly an issue with high confidence. For example, if an issue such as "variable is not defined" was flagged, the subagent's job would be to validate that is actually true in the code. Another example would be CLAUDE.md issues. The agent should validate that the CLAUDE.md rule that was violated is scoped for this file and is actually violated. Use Opus subagents for bugs and logic issues, and sonnet agents for checklist issues.

5. Filter out any issues that were not validated in step 4. This step will give us our list of high signal issues for our review.

6. If no issues were found, go to step 8.

7. Post inline comments for each issue using `mcp__github_inline_comment__create_inline_comment` with `confirmed: true`. For each comment:
   - Provide a brief description of the issue
   - For small, self-contained fixes, include a committable suggestion block
   - For larger fixes (6+ lines, structural changes, or changes spanning multiple locations), describe the issue and suggested fix without a suggestion block
   - Post a committable suggestion only when committing it fixes the issue entirely.

   Post one comment per unique issue.

8. Hide each previous review of yours that has a verdict body, so that only the newest verdict stays visible. The gh CLI has no subcommand for this, so use `gh api graphql` with the `minimizeComment` mutation and the `OUTDATED` classifier.

9. Post one review with `gh pr review`, even when no issues were found. Give the pull request one verdict, and use the flag of that verdict:
   - LGTM: no issues. Use `--approve`. Label: "**Verdict**: ✅ LGTM"
   - Comment: only minor issues. Use `--approve`. Label: "**Verdict**: 💬 Comment"
   - Request Changes: at least one issue blocks the merge. Use `--request-changes`. Label: "**Verdict**: 🚨 Request Changes"

   Write the review body in this format:

   ```markdown
   **Verdict**: 🚨 Request Changes

   Blocking (2):
   - `src/app.py:42` — the parser drops the last record. The output is incomplete.
   - `src/app.py:57` — the retry loop never stops on a permanent error.

   Minor (1):
   - `docs/usage.md:7` — the example command names a flag that does not exist.
   ```

   Rules for the issue list:
   - Write one item per issue, on one line. Start with the `file:line` anchor.
   - State the issue and its result, not the mechanism or the fix.
   - Omit an empty group.

   If no issues were found, write the body in this format:

   ```markdown
   **Verdict**: ✅ LGTM

   > Make it work, make it right, make it fast. — Kent Beck

   The change makes the retry loop right before it makes it fast, so each step is safe to ship alone.
   ```

   Rules for the wisdom:
   - The quote above is an example. Choose the quote for each change.
   - Quote one real piece of coding wisdom and name its author. Do not invent a quote.
   - Pick the wisdom that this change shows. In one sentence, tell the author how the change shows it, to cheer them for the good work.

Use this list when evaluating issues in Steps 3 and 4 (these are false positives, do NOT flag):

- Pre-existing issues
- Something that appears to be a bug but is actually correct
- Pedantic nitpicks that a senior engineer would not flag
- General code quality concerns (e.g., lack of test coverage, general security issues) unless explicitly required in CLAUDE.md or the checklist of agent 3
- Issues mentioned in CLAUDE.md but explicitly silenced in the code (e.g., via a lint ignore comment)

Notes:

- Use gh CLI to interact with GitHub (e.g., fetch pull requests, create comments). Do not use web fetch.
- Track your progress in `TASKS.md` at the repository root. Before step 1, write each step as an open checkbox. Mark a step `- [x]` when it is done.
- You must cite and link each issue in inline comments (e.g., if referring to a CLAUDE.md, include a link to it).
- When linking to code in inline comments, follow the following format precisely, otherwise the Markdown preview won't render correctly: https://github.com/dino-su/lazydiff/blob/<full-sha>/src/git.rs#L10-L15
  - Requires full git sha
  - You must provide the full sha. Commands like `https://github.com/owner/repo/blob/$(git rev-parse HEAD)/foo/bar` will not work, since your comment will be directly rendered in Markdown.
  - Repo name must match the repo you're code reviewing
  - # sign after the file name
  - Line range format is L[start]-L[end]
  - Provide at least 1 line of context before and after, centered on the line you are commenting about (eg. if you are commenting about lines 5-6, you should link to `L4-L7`)
