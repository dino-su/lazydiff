# lazydiff: review changes against HEAD

```gherkin
Feature: Review changes against HEAD
  As a developer working alongside a coding agent,
  I want one light terminal view of what changed since my last commit,
  so that I can follow the agent's edits, stage them, and jump into my editor.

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

  Rule: The view follows changes made outside the app within 1 second

    Scenario Outline: A change from another program appears without a key press
      When another program <action>
      Then the view MUST show <result> within 1 second

      Examples:
        | action                                  | result                           |
        | appends "live-edit" to the selected file | "+live-edit" in the diff pane   |
        | creates "new.txt"                        | "?? new.txt" in the file list   |
        | commits every change                     | "Changes (0)"                   |
        | runs "git reset --soft HEAD~1"           | the files of that commit as staged |
        | runs "git fetch" and finds 1 new commit  | "↓1" in the branch panel        |
        | runs "git checkout -b feature"           | "feature" in the branch panel   |

    Scenario: The selected file stays selected when other files change
      Given "b.txt" is selected
      When another program edits "d.txt"
      Then "b.txt" MUST stay selected

    Scenario: The nearest file is selected when the selected file stops changing
      Given the file list shows "a.txt", "b.txt" and "c.txt", and "b.txt" is selected
      When another program restores "b.txt" to its HEAD content
      Then "c.txt" MUST be selected

    Scenario: A change appears within 1 second while another program keeps writing
      Given another program appends a line to "a.txt" every 20 ms
      When another program creates "new.txt"
      Then the file list MUST show "?? new.txt" within 1 second

    Scenario: Writes to ignored files do not refresh the view
      Given ".gitignore" ignores "build/"
      When another program writes to "build/out.log" every 50 ms for 3 seconds
      Then lazydiff MUST NOT run `git status` during those 3 seconds

  Rule: Keys respond at once, even while git is slow

    Scenario: Keys respond while git is slow
      Given every `git status` and `git diff` takes 0.5 seconds
      And the file list shows "a.txt" and "b.txt", and "a.txt" is selected
      When I press "j"
      Then "b.txt" MUST be selected within 100 ms
      And the diff pane MUST show the diff of "b.txt" once git answers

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

  Rule: I can jump to my editors without losing the view

    Scenario: "e" edits the selected file in nvim inside the same terminal
      Given "a.txt" is selected
      When I press "e"
      Then nvim MUST open "a.txt" in this terminal
      When I append "from-nvim" and quit nvim with ":wq"
      Then lazydiff MUST be back
      And the diff pane MUST show "+from-nvim"

    Scenario: Changes made while nvim is open appear on return
      Given I pressed "e" and nvim is open
      When another program creates "zz.txt"
      And I quit nvim
      Then the file list MUST show "?? zz.txt"

    Scenario: "o" opens the repository in Zed and keeps lazydiff running
      When I press "o"
      Then Zed MUST open the repository root
      And the status line MUST say "opened <repository root> in Zed"
      And lazydiff MUST still respond to keys

  Rule: lazydiff leaves the terminal as it found it

    Scenario Outline: Quitting
      When I press "<key>"
      Then lazydiff MUST exit with code 0
      And the terminal MUST be back in its normal mode, with echo on

      Examples:
        | key    |
        | q      |
        | Esc    |
        | Ctrl-c |

    Scenario: Starting outside a git repository
      Given I am in "/tmp/notrepo", which is not inside a git repository
      When I run `lazydiff`
      Then lazydiff MUST print "lazydiff: /tmp/notrepo is not inside a git repository"
      And lazydiff MUST exit with code 1
```
