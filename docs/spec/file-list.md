# lazydiff: file list

Feature: The file list
  As a developer working alongside a coding agent,
  I want to see every changed file and act on the one I pick,
  so that I can stage, discard or copy it without leaving the view.

  Background:
    Given I am in a git repository whose last commit is "init commit" on branch "main"
    And I start `lazydiff`

  Rule: The file list shows every file that differs from HEAD, with its git status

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
        | r.txt   | renamed from "old.txt" and staged       | R· r.txt  |

    Scenario: A clean work tree shows an empty list
      Given nothing differs from HEAD
      Then the file list MUST be titled "Changes (0)"
      And the diff pane MUST show "No changes against HEAD."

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

  Rule: Space toggles whether the selected file is staged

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
      Given the selected file shows "R· r.txt", renamed from "old.txt"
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

  Rule: "d" discards every change to the selected file against HEAD, after I confirm with "y"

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
      Given the selected file shows "R· r.txt", renamed from "old.txt"
      When I press "d" and then "y"
      Then the file "r.txt" MUST NOT exist
      And the file "old.txt" MUST hold its HEAD content
      And `git status --short` MUST list neither "r.txt" nor "old.txt"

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

  Rule: "y" copies the selected file's name or path, in the form I choose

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
