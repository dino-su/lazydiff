# lazydiff: file list

Feature: The file list
  As a developer working alongside a coding agent,
  I want to see every changed file and pick one,
  so that I know where the work is and what is left to review.

  Background:
    Given I am in a git repository whose last commit is "init commit" on branch "main"
    And I start `lazydiff`

  Rule: The file list shows every file that differs from HEAD, with its git status

    Property: Every file that differs from HEAD has exactly one row. A renamed file's old and new names share one row.
    Check: none. The scenarios below are examples.
    Known failure: after "git rm --cached a.txt", with "a.txt" still on disk, the list shows both "D· a.txt" and "?? a.txt".

    Scenario Outline: Each kind of change is listed with its status
      Given the file "<file>" is <change>
      Then the file list MUST show "<row>"

      Examples:
        | file    | change                                  | row       |
        | a.txt   | modified and not staged                 | ·M a.txt  |
        | b.txt   | new and staged                          | A· b.txt  |
        | c.txt   | deleted and not staged                  | ·D c.txt  |
        | d.txt   | new and not tracked                     | ?? d.txt  |
        | m.txt   | staged, then modified again             | MM m.txt  |
        | r.txt   | renamed from "old.txt" and staged       | R· r.txt ← old.txt |

    Scenario: A clean work tree shows an empty list
      Given nothing differs from HEAD
      Then the file list MUST be titled "Changes (0)"
      And the diff pane MUST show "No changes against HEAD."

  Rule: Files are grouped under their folders, so I can see where the work is

    Scenario: Each folder has one row above its files
      Given "README.md", "src/git.rs", "src/main.rs", "src/ui/panes/diff.rs" and "tests/a.sh" are modified and not staged
      Then the file list MUST show these rows in this order:
        | row            |
        | ·M README.md   |
        | ▼ src          |
        |   ·M git.rs    |
        |   ·M main.rs   |
        |   ▼ ui/panes   |
        |     ·M diff.rs |
        | ▼ tests        |
        |   ·M a.sh      |

    Scenario: A repository inside an untracked folder is one row with its name
      Given the untracked folder "tools/" holds "z.txt" and the git repository "dep/"
      Then the file list MUST show these rows in this order:
        | row         |
        | ▼ tools     |
        |   ?? dep/   |
        |   ?? z.txt  |

    Scenario Outline: A renamed file shows its new name, then its old name, with the old folder only when the folder changed
      Given "<old>" is renamed to "<new>" and staged
      Then the file list MUST show "<row>" under "▼ <folder>"

      Examples:
        | old         | new         | folder | row                    |
        | src/one.txt | src/two.txt | src    | R· two.txt ← one.txt   |
        | old.txt     | docs/new.txt | docs  | R· new.txt ← old.txt   |
        | src/one.txt | docs/two.txt | docs  | R· two.txt ← src/one.txt |

    Scenario: A renamed file's new name stays readable in a narrow terminal
      Given the terminal is 80 columns wide
      And "src/components/dashboard/overview.txt" is renamed to "docs/guide.txt" and staged
      Then the file list MUST show "R· guide.txt ←" under "▼ docs"

    Scenario: The selection skips folders
      Given the file list shows "·M a.txt", then "▼ src", then "·M main.rs"
      And "a.txt" is selected
      When I press "j"
      Then "src/main.rs" MUST be selected

    Scenario: Going back to the first file of a scrolled list shows its folder
      Given 60 files in "src/" have changed and the last one is selected
      When I press "k" until the first file is selected
      Then the top row of the file list MUST be "▼ src"

  Rule: The file name's color shows how much of the file is staged

    Scenario Outline: File name colors
      Given the file list shows "<row>"
      Then the name "<name>" MUST be shown in <color>

      Examples:
        | row      | name  | color                     |
        | ·M a.txt | a.txt | the default text color    |
        | M· b.txt | b.txt | green                     |
        | MM m.txt | m.txt | yellow                    |

    Scenario: The selected file keeps its status colors
      Given "m.txt" is selected and shows "MM m.txt"
      Then its row MUST start with "▌"
      And the first "M" MUST be shown in green and the second in red

  Rule: I move between files with the keyboard or the mouse

    Scenario Outline: Keys move the selection one file at a time
      Given the file list shows "a.txt", "b.txt" and "c.txt"
      And "b.txt" is selected
      When I press "<key>"
      Then "<selected>" MUST be selected
      And the diff pane MUST show the diff of "<selected>"

      Examples:
        | key  | selected |
        | j    | c.txt    |
        | Down | c.txt    |
        | k    | a.txt    |
        | Up   | a.txt    |

    Scenario: Clicking a file selects it
      Given the file list shows "a.txt", "b.txt" and "c.txt"
      When I click "c.txt" in the file list
      Then "c.txt" MUST be selected

    Scenario: Clicking a scrolled list selects the file I see
      Given 40 files have changed and the list has scrolled so that "f18.txt" is the top visible row
      When I click the fourth visible row
      Then "f21.txt" MUST be selected

    Scenario Outline: Clicking outside the file rows keeps the selection
      Given "a.txt" is selected
      When I click <place>
      Then "a.txt" MUST stay selected

      Examples:
        | place                           |
        | the diff pane                   |
        | the branch panel                |
        | the border of the file list     |
        | the empty space below the files |
        | a folder row                    |
