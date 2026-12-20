# lazydiff: review changes against HEAD

Feature: Review changes against HEAD
  As a developer working alongside a coding agent,
  I want one light terminal view of what changed since my last commit,
  so that I can follow the agent's edits, stage them, and jump into my editor.

  Each panel has its own feature file: file-list.md, diff-pane.md and branch-panel.md.
  This file holds the rules that span the whole view.

  Background:
    Given I am in a git repository whose last commit is "init commit" on branch "main"
    And I start `lazydiff`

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
