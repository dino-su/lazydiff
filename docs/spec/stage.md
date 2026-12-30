# lazydiff: stage

Feature: Stage and unstage a file
  As a developer working alongside a coding agent,
  I want to stage the file I have reviewed with one key,
  so that what is left unstaged is what I still need to check.

  Background:
    Given I am in a git repository whose last commit is "init commit" on branch "main"
    And I start `lazydiff`

  Rule: Space toggles whether the selected file is staged

    Property: Space changes only what is staged. It never changes a file in the work tree.
    Check: none covers all inputs. The scenarios below test examples.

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
      Given the selected file shows "R· old.txt → r.txt"
      When I press "Space"
      Then the file list MUST show "·D old.txt" and "?? r.txt"
      And "r.txt" MUST stay selected

    Scenario: Unstaging works before the first commit
      Given a repository with no commits where "x.txt" is staged
      When I press "Space" on "A· x.txt"
      Then the file list MUST show "?? x.txt"

    Scenario: Enter does not stage
      Given the selected file shows "·M a.txt"
      When I press "Enter"
      Then the file list MUST still show "·M a.txt"
