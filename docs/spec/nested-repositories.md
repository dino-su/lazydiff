# lazydiff: nested repositories

Feature: Nested repositories in the file list
  As a developer working alongside a coding agent,
  I want to see and act on the changes of the repositories inside mine,
  so that I do not need a second lazydiff.

  Background:
    Given I am in a git repository whose last commit is "init commit" on branch "main"
    And I start `lazydiff`

  Rule: Each nested repository's files follow the outer repository's files, under a header with its folder

    Scenario: Each repository has its own section
      Given ".gitignore" ignores "wiki/", which holds its own git repository
      And "a.txt" is modified and not staged
      And in "wiki/", "Home.md" is modified and not staged, and "new.md" is new and not tracked
      Then the file list MUST be titled "Changes (3)"
      And the file list MUST show these rows in this order:
        | row        |
        | ·M a.txt   |
        | wiki/      |
        | ·M Home.md |
        | ?? new.md  |

    Scenario: A nested repository with no changes has no section
      Given ".gitignore" ignores "wiki/", which holds its own git repository
      And "a.txt" is modified and not staged
      And nothing in "wiki/" differs from its HEAD
      Then the file list MUST show only the row "·M a.txt"

    Scenario: The selection skips the header
      Given the file list shows "·M a.txt", then the header "wiki/", then "·M Home.md"
      And "a.txt" is selected
      When I press "j"
      Then "wiki/Home.md" MUST be selected
      And the diff pane MUST show the diff of "wiki/Home.md"

    Scenario: Clicking a header keeps the selection
      Given the file list shows "·M a.txt", then the header "wiki/", then "·M Home.md"
      And "a.txt" is selected
      When I click the header "wiki/"
      Then "a.txt" MUST stay selected

    Scenario Outline: Acting on a file of a nested repository acts inside that repository
      Given ".gitignore" ignores "wiki/", which holds its own git repository
      And "wiki/Home.md" is selected and shows "·M Home.md"
      When I <action>
      Then <result>
      And `git status --short` in the outer repository MUST NOT change

      Examples:
        | action                  | result                                                         |
        | press "Space"           | `git -C wiki status --short` MUST list "M  Home.md"            |
        | press "d" and then "y"  | `git -C wiki status --short` MUST NOT list "Home.md"           |
        | press "e"               | nvim MUST open "wiki/Home.md"                                  |
        | press "y" and then "2"  | the clipboard MUST hold "wiki/Home.md"                         |

    Scenario: The discard prompt names the file from the outer repository's root
      Given "wiki/Home.md" is selected
      When I press "d"
      Then the discard prompt MUST ask "Discard all changes to wiki/Home.md? y/n"
