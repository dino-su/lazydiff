# lazydiff: discard

Feature: Discard a file's changes
  As a developer working alongside a coding agent,
  I want to throw away a change I do not want,
  so that I can reject the agent's work without leaving the view.

  Background:
    Given I am in a git repository whose last commit is "init commit" on branch "main"
    And I start `lazydiff`

  Rule: "d" discards every change to the selected file against HEAD, after I confirm with "y"

    Property: No file changes before I confirm with "y".
    Property: After I confirm, only the file that the prompt names changes. If it was renamed, its old file
    also comes back, but never over a file that now has the old name.
    Check: none. The scenarios below are examples.

    Scenario: "d" asks before it discards
      Given "a.txt" is selected and shows "·M a.txt"
      When I press "d"
      Then the discard prompt MUST ask "Discard all changes to a.txt? y/n"
      And the file list MUST still show "·M a.txt"

    Scenario Outline: "y" makes the file match HEAD again
      Given the selected file shows "<before>"
      When I press "d" and then "y"
      Then the file list MUST NOT show "<path>"
      And `git status --short` MUST NOT list "<path>"
      And the file "<path>" MUST <on disk>
      And the status line MUST say "discarded <path>"

      Examples:
        | before     | path    | on disk                           |
        | ·M a.txt   | a.txt   | hold its HEAD content             |
        | M· q.txt   | q.txt   | hold its HEAD content             |
        | MM m.txt   | m.txt   | hold its HEAD content             |
        | ·D c.txt   | c.txt   | exist again with its HEAD content |
        | A· new.txt | new.txt | not exist                         |
        | AM new.txt | new.txt | not exist                         |
        | ?? u.txt   | u.txt   | not exist                         |

    Scenario: Discarding a staged rename restores the old file
      Given the selected file shows "R· r.txt ← old.txt"
      When I press "d" and then "y"
      Then the file "r.txt" MUST NOT exist
      And the file "old.txt" MUST hold its HEAD content
      And `git status --short` MUST list neither "r.txt" nor "old.txt"

    Scenario: Discarding a staged rename keeps a new file that has the old name
      Given the selected file shows "R· r.txt ← old.txt"
      And a new "old.txt" holds "precious"
      When I press "d" and then "y"
      Then the file "r.txt" MUST NOT exist
      And the file "old.txt" MUST still hold "precious"
      And the file list MUST show "·M old.txt"

    Scenario: Discarding a file whose name has wildcard characters keeps the files that the wildcards match
      Given "pages/[id].tsx" and "pages/i.tsx" are modified, and "pages/[id].tsx" is selected
      When I press "d" and then "y"
      Then the file "pages/[id].tsx" MUST hold its HEAD content
      And "pages/i.tsx" MUST keep its changes

    Scenario: Discarding a copy keeps the changes to its source
      Given git is set to detect copies
      And "b2.txt" is a staged copy of "a.txt" and shows "A· b2.txt", and "a.txt" is also modified
      When I press "d" and then "y"
      Then the file "b2.txt" MUST NOT exist
      And "a.txt" MUST keep its changes

    Scenario: Discarding works before the first commit
      Given a repository with no commits where "x.txt" is staged
      When I press "d" and then "y" on "A· x.txt"
      Then the file "x.txt" MUST NOT exist
      And the file list MUST be titled "Changes (0)"

    Scenario Outline: Any key other than "y" keeps the changes
      Given "a.txt" is selected and shows "·M a.txt"
      When I press "d" and then "<key>"
      Then the discard prompt MUST close
      And the file list MUST still show "·M a.txt"
      And lazydiff MUST keep running

      Examples:
        | key    |
        | n      |
        | Esc    |
        | q      |
        | Ctrl-y |

    Scenario: The mouse does nothing while the discard prompt is open
      Given "a.txt" is selected and the discard prompt is open
      When I click "c.txt" in the file list
      Then "a.txt" MUST stay selected
      And the discard prompt MUST stay open

    Scenario: "y" discards the file the prompt names, even if the list changed
      Given the discard prompt asks "Discard all changes to b.txt? y/n"
      When another program restores "b.txt" to its HEAD content and "c.txt" becomes selected
      And I press "y"
      Then "c.txt" MUST keep its changes

    Scenario: "y" discards the file as it is when I confirm, not as it was when the prompt opened
      Given the discard prompt asks "Discard all changes to u.txt? y/n" while the file list shows "?? u.txt"
      When another program runs `git add u.txt`
      And I press "y"
      Then the file "u.txt" MUST NOT exist
      And `git status --short` MUST NOT list "u.txt"

    Scenario: "Ctrl-d" still scrolls the diff
      Given the diff pane shows a 200-line diff from the top
      When I press "Ctrl-d"
      Then the diff pane MUST scroll down
      And the discard prompt MUST NOT open
