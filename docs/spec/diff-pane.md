# lazydiff: diff pane

Feature: The diff pane
  As a developer working alongside a coding agent,
  I want to read the selected file's whole change against HEAD,
  so that I can judge it before I stage or discard it.

  Background:
    Given I am in a git repository whose last commit is "init commit" on branch "main"
    And I start `lazydiff`

  Rule: The diff pane shows the selected file's diff against HEAD

    Scenario Outline: The diff covers staged and unstaged changes together
      Given the file "<file>" is <change>
      When I select "<file>"
      Then the diff pane MUST show the line "<line>"

      Examples:
        | file  | change                                   | line                |
        | a.txt | modified by appending "changed"          | +changed            |
        | c.txt | deleted, and it contained "gone"         | -gone               |
        | d.txt | new and not tracked, containing "hello"  | +hello              |
        | m.txt | staged with "m2", then appended "m3"     | +m3                 |
        | r.txt | renamed from "old.txt" and staged        | rename from old.txt |

    Scenario Outline: Diff lines are colored by their kind
      When I select a file whose diff has a "<line kind>" line
      Then that line MUST be shown in <color>

      Examples:
        | line kind | color |
        | +         | green |
        | -         | red   |
        | @@        | cyan  |

  Rule: I scroll a long diff without changing the selected file

    Scenario Outline: Scroll keys move the diff by half a pane or by one line
      Given the diff pane is 27 lines tall
      And it shows a 200-line diff from 14 lines below its top
      When I press "<key>"
      Then the diff pane MUST show the diff from <below> lines below its top

      Examples:
        | key    | below |
        | Ctrl-d | 27    |
        | Ctrl-u | 1     |
        | J      | 15    |
        | K      | 13    |

    Scenario Outline: The mouse wheel scrolls the diff wherever the pointer is
      Given "long.txt" is selected and its diff is shown from the top
      When I scroll the wheel down one notch over <place>
      Then the diff pane MUST start 3 lines further down
      And "long.txt" MUST stay selected

      Examples:
        | place          |
        | the diff pane  |
        | the file list  |

    Scenario: Selecting another file shows its diff from the top
      Given the diff of "long.txt" is scrolled down 26 lines
      When I select "a.txt" and then "long.txt" again
      Then the diff pane MUST start at the top of the diff of "long.txt"
