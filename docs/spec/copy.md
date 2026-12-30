# lazydiff: copy

Feature: Copy a file's name or path
  As a developer working alongside a coding agent,
  I want to copy the selected file's name or path,
  so that I can point the agent or another tool at it.

  Background:
    Given I am in a git repository whose last commit is "init commit" on branch "main"
    And I start `lazydiff`

  Rule: "y" copies the selected file's name or path, in the form I choose

    Property: For every selected file whose path is valid UTF-8, the clipboard changes only when I choose
    a form, and then it holds exactly that form of the file's name or path, with nothing added.
    Property: From an open copy menu, each choice, "Esc" and "q" closes the menu, and lazydiff keeps running.
    Check: none covers all inputs. The scenarios below test examples.

    Scenario Outline: Choosing how to copy
      Given the repository root is "/home/me/project"
      And "src/deep/file.rs" is selected
      When I press "y"
      Then the copy menu MUST list "1 file name file.rs", "2 relative path src/deep/file.rs" and "3 absolute path /home/me/project/src/deep/file.rs"
      When I choose with <keys>
      Then the clipboard MUST hold "<copied>"
      And the status line MUST say "copied <copied>"
      And "src/deep/file.rs" MUST stay selected

      Examples:
        | keys            | copied                           |
        | "1"             | file.rs                          |
        | "j" then Enter  | src/deep/file.rs                 |
        | "3"             | /home/me/project/src/deep/file.rs |
        | "k" then Enter  | file.rs                          |

    Scenario Outline: Closing the copy menu without copying
      Given the clipboard holds "SENTINEL"
      And the copy menu is open
      When I press "<key>"
      Then the copy menu MUST close
      And the clipboard MUST still hold "SENTINEL"
      And lazydiff MUST keep running

      Examples:
        | key |
        | Esc |
        | q   |

    Scenario: The mouse does nothing while the copy menu is open
      Given "src/deep/file.rs" is selected and the copy menu is open
      When I click "a.txt" in the file list
      Then "src/deep/file.rs" MUST stay selected
      And the copy menu MUST stay open
