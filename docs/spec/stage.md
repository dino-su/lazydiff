# lazydiff: stage

Feature: Stage and unstage a file
  As a developer working alongside a coding agent,
  I want to stage the file I have reviewed with one key,
  so that what is left unstaged is what I still need to check.

  Background:
    Given I am in a git repository whose last commit is "init commit" on branch "main"
    And I start `lazydiff`

  Rule: Space toggles whether the selected file is staged

    Property: Space changes only what is staged, and only for the selected file. If it was renamed, unstaging also
    covers its old name. Space never changes a file in the work tree.
    Check: none. The scenarios below are examples.

    Scenario Outline: Space stages a file with unstaged changes, and unstages a fully staged file
      Given the selected file shows "<before>"
      When I press "Space"
      Then the file list MUST show "<after>"
      And `git status --short` MUST agree with the file list
      And the same file MUST stay selected

      Examples:
        | before    | after     |
        | ·M a.txt  | M· a.txt  |
        | M· a.txt  | ·M a.txt  |
        | ·D c.txt  | D· c.txt  |
        | D· c.txt  | ·D c.txt  |
        | ?? d.txt  | A· d.txt  |
        | A· d.txt  | ?? d.txt  |
        | MM m.txt  | M· m.txt  |

    Scenario: Unstaging a staged rename unstages both sides
      Given the selected file shows "R· r.txt ← old.txt"
      When I press "Space"
      Then the file list MUST show "·D old.txt" and "?? r.txt"
      And "r.txt" MUST stay selected

    Scenario Outline: Space leaves the files that a name's wildcard characters match as they are
      Given "pages/[id].tsx" and "pages/i.tsx" both show "<before>", and "pages/[id].tsx" is selected
      When I press "Space"
      Then "pages/[id].tsx" MUST show "<after>"
      And "pages/i.tsx" MUST still show "<before>"

      Examples:
        | before | after |
        | ·M     | M·    |
        | M·     | ·M    |

    Scenario: Unstaging a copy keeps its source staged
      Given git is set to detect copies
      And "b2.txt" is a staged copy of "a.txt" and shows "A· b2.txt", and "a.txt" shows "M· a.txt"
      When I press "Space" on "b2.txt"
      Then the file list MUST show "?? b2.txt" and "M· a.txt"

    Scenario: Unstaging works before the first commit
      Given a repository with no commits where "x.txt" is staged
      When I press "Space" on "A· x.txt"
      Then the file list MUST show "?? x.txt"

    Scenario: Enter does not stage
      Given the selected file shows "·M a.txt"
      When I press "Enter"
      Then the file list MUST still show "·M a.txt"
