# Prototypes

A change of a screen shown on the real front end while a task is planned, and the build that begins from the code picked.

## The tool, the board and the build

- When the screen runs in a browser it is shown instead of drawn: `Prototype` (`crates/cli/src/prototype.rs`, offered by `workspace::session` in a board task whose commands stay in the sandbox, and answering only in plan mode) runs the project's own front end with mocked data in the draft.
  `prepare` copies the files git lists in one repository to `.agents/prototype/<repository>` (`copying.rs`, 300 MB at most, one name at a time through `local::beneath`, which follows no link on the way to what it reads, writes or removes), which plan mode lets `Write` and `Edit` change, and gives the switch, `prototype_<8 hex digits>` of the task: the address picks the options (`?<switch>=List:0,Filter:1`) and every mock goes in a folder of that name.
  `show` installs, writes what changed as a patch without that folder (`patching.rs`, 1 MB at most: the copy against the project as it was at `prepare`, both taken into `<home>/board/prototypes/<task>/copies/<repository>`, which no agent or container reaches, and compared there by a git of its own, so what the project gained meanwhile is never taken back; taken again after the pictures, so what the serve command wrote is in it, which on a worker one more command brings back first), serves, takes a picture of every mix (3 decisions of 3 options at most; two equal pictures are refused) and stops the server and the container (`showing.rs`); then it asks as `DrawScreen` does (`draw_screen::picked`).
  `prepare` refuses a folder there that no prototype made.
  A failure, one of the board keeping the pictures included, answers with the end of the log; after 3 in a row or 10 minutes of work it says to use `DrawScreen` (`tries.rs`), as it does with no network or too little memory.
  One runs at a time on the server (`turns.rs`, a lock on `board/prototyping`), and as many as its tasks on a worker.
  The pictures (5 MB each at most, what the board keeps) and the patch are left in `<home>/board/prototypes/<task>/shown` (`handing.rs`) and told by `{"type":"prototype","shown":{...}}` before the question, which is asked only once the board wrote an empty `answer` there, while a reason fails the call; the board (`drawing/prototyped.rs`) checks and moves them to `images/<task>`, writes the drawing file's second kind (`toolbox::prototype::Shown`: `shots` by mix in place of `screen` and `html`) and turns the running item into a drawing, so picks, restarts and messages keep the same rules.
  A call that showed nothing is no drawing and leaves no row.
  A settled decision comes with all its options and `picked`, which goes first and keeps its place in the address (`at`).
  The copy and what it is compared with go by every way out of planning (`unprototyped`: a plan accepted or dismissed, a move, any turn past planning), by the names in `copies` alone, so any other file there stays; the patch stays.
  Build begins from it (`drawing/grafting.rs`): a plan accepted with a prototype hands over to a new process (`starts_over`), as another model does, and `grafts` puts the patch in the worktree of its `repository`, uncommitted, with `git apply` in the board's closed git, which changes nothing when one part does not fit or a path leaves the worktree, enters `.git` or goes through a link; one that does not fit is left in the task's `.agents/prototype.diff` to read, a file already there moved to `prototype.<n>.diff`.
  The card's `graft` says which patch was put there (`applying` while it is, so after a crash its reverse is tried first, and one already there is not put twice), so a retry, a restart or a message never does it again while a newer prototype does, and a code rewind before the build forgets it.
  The prompt that begins the build, or the next one when that was never sent (`untold`), names the picks and carries the picture of their mix.
  Before anything goes to review or is pushed (`uncleaned`, at the end of a turn), the switch's name in a file of the worktree or in its name (`git grep --untracked`, whatever the number of files; a search that failed stops the task) sends it back with the files that hold it, twice at most, and then it fails with what is left.
  The review map puts the picture of the picks (`picked` in `mapping/picked.rs`) beside its first capture with an after, or alone in the first cluster with a screen.

## The draft container and the pictures

- A third container, the draft (`sandbox/posture.rs`: `Posture` is `Open`, `Frozen` or `Draft`), is for a prototype made while planning: a command marked `<NAME>_DRAFT` (`toolbox::tasks::draft`, `<NAME>_FROZEN` wins when both are there) sees the task read only but `<task>/.agents/prototype` (`toolbox::tasks::prototype`), which it writes, with the network of the settings and none of their `mounts` and `environment`, which may hold credentials; that folder or `.agents` being a link is refused.
  The session's open container ends before a draft starts and none starts meanwhile, so nothing swaps that folder while Docker resolves it.
  Only the `Prototype` tool marks its commands so.
  `local::capture` takes a picture of what is served there: `Shell::draft` gives the draft's sandbox and `Sandbox::captured(&Shot, cancelled)` answers a PNG of the size asked.
  Chromium runs once per picture in a container of the station's image with no mount and no capability, in the network of the draft's container, and opens only a path of `127.0.0.1` at the port named; a port where nothing answers, a page of one flat color (its picture is as small as an empty page's of that size) and a server with less than 700 MB free are errors that say so.

## On a worker

- A draft runs in a third container of the task, whose only writable mount is the prototype's part of the task's volume (`program/mounting.rs`, `volume-subpath`), and a picture (`shot` in the `Spec`) in a container of the station's image, which the worker builds itself (`capture::ready`).
  A worker says what it knows with every `next` (`knows`, now `draft`, only where its runtime mounts a part of a volume, tried once with an empty image: `mounting::parts`), makes a draft's container again when the folder it writes was replaced (`lives`; sending everything again empties that folder and keeps it, so a draft starting meanwhile finds it), and `Hub::open` refuses a draft to one that does not say it, with word to update it (`REFUSED` on the relay's line); a draft also crosses marked `frozen`, so an older one could only run it read only.
- The prototype folder has no `.git`, so git lists it with the first worktree's own (`Place::drafted`, `drafted` in `scripts.rs`) and what its `.gitignore` names stays there too, but for the files the repository tracks (listed by each worktree's index, none through a link); a draft that changed more than 20 MB of the rest brings nothing back and says so.
