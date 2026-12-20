# lazydiff: branch panel

Feature: The branch panel
  As a developer working alongside a coding agent,
  I want to see where my branch stands,
  so that I do not lose track of commits to push or pull.

  Background:
    Given I am in a git repository whose last commit is "init commit" on branch "main"
    And I start `lazydiff`

  Rule: The branch panel under the file list shows where my work stands

    Scenario Outline: The panel shows branch, upstream, ahead and behind, and the last commit
      Given <situation>
      Then the branch panel MUST show "<first line>"
      And the branch panel MUST show "<second line>"

      Examples:
        | situation                                                      | first line                 | second line                   |
        | "main" tracks "origin/main" with 1 local commit not pushed     | main → origin/main ↑1      | 541c9bc local unpushed commit |
        | "main" is also 1 commit behind after "git fetch"               | main → origin/main ↑1 ↓1   | 541c9bc local unpushed commit |
        | I am on the new branch "feature" with no upstream              | feature (no upstream)      | 541c9bc local unpushed commit |
        | HEAD is detached                                               | HEAD (no branch) (no upstream) | b35257c first commit      |
        | the repository has no commits yet on "main"                    | main (no upstream)         | no commits yet                |

  Rule: The branch panel shows two lines for every repository, the outer repository first

    Scenario: A nested repository's branch is shown even when it has no changes
      Given ".gitignore" ignores "wiki/", which holds its own git repository
      And "wiki/" is on branch "master" with no upstream, and its last commit is "8f3e2a1 add home"
      And nothing in "wiki/" differs from its HEAD
      Then the branch panel MUST show these lines in this order:
        | line                       |
        | main (no upstream)         |
        | b35257c init commit        |
        | wiki/ master (no upstream) |
        | 8f3e2a1 add home           |
