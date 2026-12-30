# lazydiff: review changes against HEAD

Feature: Review changes against HEAD
  As a developer working alongside a coding agent,
  I want one light terminal view of what changed since my last commit,
  so that I can follow the agent's edits, stage them, and jump into my editor.

  Each panel has its own feature file: file-list.md, diff-pane.md and branch-panel.md.
  So does each action on a file: stage.md, discard.md and copy.md.
  nested-repositories.md covers how the file list shows and acts on nested repositories.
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

    Scenario Outline: A git command in a linked worktree appears without a key press
      Given I start `lazydiff` in a linked worktree made with "git worktree add"
      And "a.txt" is modified and <before>
      When another program runs "<command>" in that worktree
      Then the view MUST show <result> within 1 second

      Examples:
        | before     | command                    | result                        |
        | not staged | git add a.txt              | "M· a.txt" in the file list   |
        | staged     | git restore --staged a.txt | "·M a.txt" in the file list   |
        | staged     | git commit -m all          | "Changes (0)"                 |
        | not staged | git checkout -b feature    | "feature" in the branch panel |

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

  Rule: "s" hides the sidebar, so a narrow terminal has room for the diff

    Scenario: "s" gives the sidebar's width to the diff pane, and gives it back
      Given "a.txt" is selected
      When I press "s"
      Then the file list and the branch panel MUST NOT be shown
      And the diff pane MUST fill the width of the terminal
      When I press "s" again
      Then the file list and the branch panel MUST be shown
      And "a.txt" MUST stay selected

    Scenario: File keys work while the sidebar is hidden
      Given "a.txt" and "b.txt" are modified and not staged, and "a.txt" is selected
      And the sidebar is hidden
      When I press "j"
      Then the diff pane MUST show the diff of "b.txt"
      When I press "Space"
      Then the status line MUST say "staged b.txt"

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

  Rule: lazydiff also shows the nested repositories it finds when it starts

    A nested repository counts when git reports its folder itself as ignored or untracked.
    One inside an ignored folder, such as a package under "node_modules/", does not.

    Scenario Outline: Which nested repositories count
      Given the folder "<folder>" holds its own git repository with the changed file "a.md"
      And <ignore rule>
      When I start `lazydiff`
      Then the file list <shown> a "<folder>" section

      Examples:
        | folder            | ignore rule                           | shown         |
        | wiki/             | ".gitignore" ignores "wiki/"          | MUST show     |
        | .wiki/            | ".gitignore" ignores ".wiki/"         | MUST show     |
        | notes/            | nothing ignores "notes/"              | MUST show     |
        | build/src/        | ".gitignore" ignores "build/"         | MUST NOT show |
        | node_modules/pkg/ | ".gitignore" ignores "node_modules/"  | MUST NOT show |

    Scenario: A nested repository that nothing ignores is not also listed as an untracked folder
      Given the folder "notes/" holds its own git repository with the new file "a.md", and nothing ignores it
      When I start `lazydiff`
      Then the file list MUST show only the header "notes/", then "?? a.md"

    Scenario: A change in a nested repository appears without a key press
      Given ".gitignore" ignores "wiki/", which holds its own git repository
      When another program appends "live-edit" to "wiki/Home.md"
      Then the file list MUST show "·M Home.md" in the "wiki/" section within 1 second

    Scenario: A nested repository created while lazydiff runs shows after a restart
      Given lazydiff is running
      When another program runs `git init notes` and creates "notes/a.md"
      Then the file list MUST show "?? notes/", and MUST NOT show a "notes/" section
      When I quit and start `lazydiff` again
      Then the file list MUST show a "notes/" section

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
