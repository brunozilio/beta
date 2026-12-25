# Prototypes made with the real front end

## Why

While a task is planned, the agent shows screens to pick from with `DrawScreen`. It never opens the product: it reads the styles and writes HTML by hand, with no script and no network. The person picks an imitation, and Build then writes the screen again from zero, so what is delivered differs from what was picked.

The owner wants the options to be the product itself, running with mocked data, and what is delivered to be what was picked.

## Goals

- Each option is a screenshot of the project's own front end, with its components, fonts and styles, and mocked data.
- Every mix of picks shows its own real screenshot.
- Build starts from the code of the prototype, not from a picture.
- It works for a task placed on the central server and for one placed on a worker.
- When the front end cannot run, the person still picks, and sees that it is an illustration and why.

## Non-goals

- A clickable prototype inside the board. It may come later on top of this.
- Recordings of motion.
- Native mobile or desktop apps: they get the illustration.
- Any change for a task that changes nothing visible.

## What would make it a failure

- An illustration taken for the real product.
- A mock or a prototype switch that reaches a pull request.
- Planning that can change the task's branch or read a credential.

## Approaches

1. **Run the real front end in a disposable copy (picked by the owner).** Faithful, and the code is reused. Costs more time and tokens for each task with a screen.
2. A screenshot of the current screen with only the new part drawn. Faster, but what changes is still an imitation.
3. The real front end clickable inside the board. The most faithful, but needs a server kept up for each option and exposed safely.

## How the person sees it

The choice stays as it is: one decision at a time, A, B and C, larger on a click, the whole screen at the end, in the conversation and in the Inbox. Two things are new:

- a mark that tells the running product from an illustration, with the reason for an illustration;
- while the prototype is prepared, a row that says what is happening.

How both look is picked by the owner, from three options each, in a prototype made by running the board's own page with mocked data, before the page is changed.

## How it works

### 1. The disposable copy

- Plan mode gains a third kind of container beside the frozen one, the draft: the task mounted read-only as today, plus one writable folder, `<task>/.agents/prototype/`, and the sandbox's normal network, which installing packages needs.
- Only commands of the new tool run there. Every other command of plan mode stays frozen.
- The copy holds the files git lists in the worktree, without `.git`. Files git ignores, such as `.env`, are never copied.
- In plan mode, `Write` and `Edit` are allowed under `.agents/prototype/`, with the rule `.agents/plans/` already has. A link that leaves the folder is refused, since paths are resolved before they are judged.
- The draft gets none of the sandbox's configured `environment` and `mounts`, which may hold credentials: with a network, a command could send them out. A project that installs from a private registry therefore gets the illustration, with that reason.
- The copy is of one repository, named in `prepare`. A screen that needs changes in two repositories gets the illustration.
- On a worker, installed packages and builds stay there: bringing files back leaves out what the project's `.gitignore` names inside the copy, and what comes back is at most 20 MB.
- A worker says which kinds of container it knows. One that does not know the draft is never sent one, since it would run it as a writable container; its tasks get the illustration, asking to update the worker.
- A session without a sandbox has no draft and gets the illustration.

### 2. One prototype with every option

- The agent writes all the options in one copy. A switch read from the address picks among them: `?prototype_1a2b3c4d=List:0,Filter:1`.
- One install and one server therefore serve every mix.
- The switch has a name made for the task, `prototype_<8 hex digits>`, given by `prepare`, so looking for it later matches nothing else.
- The API is mocked in the copy, only in new files, all under one folder with that same name. A changed file that existed before is never a mock. What starts the mocks in the product's code names that folder, so it is found with the switch. No real service is called and no credential is given.
- At most 3 decisions of 3 options each, 27 screenshots.

### 3. The tool `Prototype`

Offered where `DrawScreen` is: to the main agent, in a session the board started, while planning. Two actions:

- `prepare`: makes the copy and answers with its path.
- `show`: takes the install and serve commands, the port, the path of the screen, the size and the decisions with their options. It installs, serves, waits for the port, captures every mix, stops the server and asks the person through `Front::ask_from`, as `DrawScreen` does.

A failure in `show` answers with the end of the log, so the agent can fix it and call again. After 3 failures or 10 minutes in all, it tells the agent to use `DrawScreen` with the reason.

### 4. The screenshots

- A second container, from the image the station already builds, joins the network of the draft container and runs Chromium headless on `127.0.0.1`. It mounts nothing, has no capability, and answers with the PNG on its output.
- It runs where the draft runs. On a worker, the worker builds that image from the Dockerfile compiled into the program, so nothing goes through the server's screen.
- Checked on 2026-12-25 with Docker on an Apple silicon Mac: a page served by one container, which fetched its data after 1.5 s, was captured by the other in about 0.5 s for each picture.
- Chromium's virtual time makes the page settle before the picture. A blank picture, or two options with the same picture, is refused with what was seen.

### 5. The board

- The pictures are kept in the task's `images/`, checked as the captures of the review map are.
- The drawing file gains a second kind: the pictures by mix, in place of `screen` and each option's `html`. Drawings already kept read as before.
- The pictures exist only after the capture, while a drawing is taken today from the call before the tool runs. So `show` tells the board with an event of its own, once the pictures and the patch are ready and before it asks; the board makes the item from that event. A failed attempt makes none.
- Picks, questions, restarts and a message typed in place of an answer keep the rules they have.
- When a decision is drawn again, the options of a settled one stay in the copy and every mix is captured again, so an earlier pick can still be changed. The limit of 27 holds; past it, settled decisions keep only their pick.
- `DrawScreen` gains a required `reason`, shown with the illustration mark.

### 6. Build starts from the picked code

- `show` also keeps the difference between the copy and the worktree as a patch, without the folder of mocks, 1 MB at most.
- When Build begins, the board applies the patch to the worktree, uncommitted. When it does not apply, the worktree is left untouched and the agent gets the patch to read.
- The prompt names the picks, gives the screenshot of the picked mix, and asks to keep the picked options, remove the others with the switch, and connect the real data.
- Before the task goes to review, the board looks for the switch's name in the added lines and file names. When it is there, the task goes back to the agent with what was found, twice at most; after that it stops for the person, who sees what is left.
- The review map shows the picked screenshot beside the agent's capture of the finished screen, or alone when there is none. Capturing the finished screen on a worker is left for later.

### 7. Limits

- The central server has 2 cores and 2 GB. One prototype runs there at a time; the others wait. With less than 700 MB free, or on a server where it runs out of memory, the task gets the illustration with that reason. A worker follows its own limits.
- The copy and its container go when the plan is accepted, or with the task.

## Security

- The project's scripts run while planning, before an approval, now with a network. This is new. They already run in Build under the same container: no capability, no variable, mount or credential of the server, other tasks out of reach. The task's branch stays read-only.
- What remains is what the sandbox already states: a script with a network can send the task's code out. `"network": "off"` in the sandbox settings turns prototypes into illustrations.
- The page only draws PNG files the board checked. No HTML of the project reaches the board's page.

## Order of delivery

1. What a worker says it knows, the draft container and the screenshots, on the server and on a worker.
2. The tool `Prototype`, the prompt and the illustration's reason.
3. The owner picks how the mark and the waiting row look; then the page.
4. Build from the patch, and the check for what must not stay.

## How it is verified

- Unit tests for each part, written with it, and `make check`.
- End to end with Docker: a small Vite project with 2 decisions of 2 options gives 4 different pictures, and the picked patch applies.
- A failing install, a port that never opens and a blank page each end in an illustration with its reason.
- One real task on the server and one on the MacBook worker, opened in a browser.

## Calls made here, not by the owner

One copy with a switch instead of a copy for each option; 3 decisions at most; 3 failures or 10 minutes before the illustration; one prototype at a time on the server; one repository in each prototype; no credentials in the draft; two returns to the agent; the check that sends the task back when a mock stays.
