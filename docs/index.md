---
lede: A drop-in replacement for `git worktree add`. The new worktree shares disk blocks with a checkout you already have, so it costs almost no disk until you change a file.
install:
  - label: Homebrew
    command: brew install alltuner/tap/git-sprout
  - label: Cargo
    command: cargo install git-sprout
  - label: From source
    command: git clone https://github.com/alltuner/git-sprout.git && cd git-sprout && cargo install --path crates/git-sprout
install_note: Then run `git sprout add ../feature -b feature` where you would run `git worktree add`.
usage:
  lang: sh
  code: |
    git sprout add ../feature -b feature
  caption: It takes every argument that `git worktree add` takes.
demo:
  - terminal: |
      # In a clone of git-sprout, on APFS
      $ git sprout add ../feature -b feature
      Preparing worktree (new branch 'feature')
      HEAD is now at a817540 chore(main): release git-sprout 0.1.6 (#42)
      # Count the files it cloned
      $ SPROUT_STATS=1 git sprout add ../fix -b fix 2>&1 | grep -o '"cloned":[0-9]*'
      "cloned":119
    caption: Both commands run in a fresh clone of git-sprout on APFS. The second prints how many of the 119 tracked files were cloned.
facts:
  - Written in Rust
  - MIT license
  - macOS, Linux and Windows
  # bench-line: - {kernel.disk.ratio} less disk on the kernel
  - 42x less disk on the kernel
features:
  - title: It is the same command
    body: Every flag `git worktree add` takes works, with the same output, hooks and index. A difference you can see is a bug.
  - title: The files are shared, not copied
    body: The new worktree uses the disk blocks of a checkout you already have. Edit a file and only the changed blocks cost space.
  - title: It saves disk, not time
    # bench-line: body: One worktree of the Linux kernel takes {kernel.disk.git} with git and {kernel.disk.sprout} with git-sprout. On a small repository, it is a little slower.
    body: One worktree of the Linux kernel takes 1883 MiB with git and 45 MiB with git-sprout. On a small repository, it is a little slower.
  - title: Nothing to configure
    body: No plugin, and no change to your repository. Where blocks cannot be shared, it runs plain `git worktree add`.
  - title: Checked against git
    body: 36 repository fixtures and 41 argument shapes are compared with real `git worktree add` on every commit, on macOS and Linux. Windows runs a core set.
  - title: Block cloning on three systems
    body: APFS on macOS, btrfs and XFS with reflinks on Linux, and ReFS on Windows. Other filesystems get plain git.
steps:
  - title: Install it
    body: Install with Homebrew or Cargo. The package puts `git-sprout` and `git-worktree-fast` on your `PATH`, and git runs them as subcommands.
    code: |
      brew install alltuner/tap/git-sprout
  - title: Make a worktree
    body: Run `git sprout add` where you would run `git worktree add`. It takes the same arguments.
    code: |
      git sprout add ../feature -b feature
  - title: Check that it cloned
    body: Set `SPROUT_STATS=1` to print what the run did. The `cloned` count is the number of paths that share blocks.
    code: |
      SPROUT_STATS=1 git sprout add ../fix -b fix
agent:
  title: Agents create a worktree for every task.
  body: Coding agents often work in a worktree of their own, and the tools that run them create and delete these all day. On a large repository, each plain `git worktree add` writes a full copy. Ask your agent to run `git sprout add` instead.
  prompt: |
    When you need a git worktree, run `git sprout add` with the same
    arguments you would give `git worktree add`.
faq:
  - q: Will it make my worktrees faster?
    # bench-line: a: No. It saves disk. On a repository of {same.size}, git takes {same.time.git} and git-sprout takes {same.time.sprout}. We claim a saving in disk, not in time.
    a: No. It saves disk. On a repository of 250 MiB, git takes 0.24 s and git-sprout takes 0.32 s. We claim a saving in disk, not in time.
  - q: Which filesystems does it work on?
    a: APFS on macOS, filesystems where `FICLONE` works on Linux (such as btrfs and XFS with reflinks), and ReFS on Windows. The new worktree must be on the same volume as a checkout of the repository. On ext4 and NTFS, it runs plain `git worktree add`.
  - q: What if it cannot share blocks?
    a: It runs `git worktree add` with your arguments and exits with git's status. You get the worktree you asked for at the usual disk cost. Git also writes any path that changes when it is checked out, such as one with a filter or CRLF conversion.
  - q: Do I have to type git sprout every time?
    a: No. A shell function can send every `git worktree add` you type to git-sprout. Tools that start git themselves, such as editors and coding agents, do not see a shell function. For them, `git sprout shim install` puts a `git` shim on `PATH`.
  - q: Why did it clone nothing?
    a: A repository that arrives as a copy has stale stat data, so git thinks every file is modified. Run `git update-index --refresh` once in the source repository. Set `SPROUT_STATS=1` to see what a run cloned and why it fell back.
  - q: What happens when I edit a file in the new worktree?
    a: The filesystem copies only the changed blocks. The source checkout stays untouched, and so does every file you did not edit.
  - q: Does it change my repository?
    a: It does not change your configuration, and it does not copy untracked or ignored files, as git does not. A cloned file keeps the modification time it had in the source checkout, which tools such as `make` can see.
---
