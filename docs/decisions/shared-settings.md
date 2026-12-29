# Decision: settings for several computers

Status: decided on 27 December 2026 for [#57](https://github.com/stokaro/viareto/issues/57). [settings.md](../settings.md#several-computers) has the format of the file.

## Question

Somebody uses several computers, also with different systems, and wants the same rules on all of them. Viareto has no server and gets none. Can a folder that the user's own tool keeps in step do it, with iCloud Drive, Dropbox, Syncthing or Git?

## What such a folder does to a file

- It delivers late, in any order, or not at all for days.
- When two computers have written, one file wins as a whole. The other one is lost, or it gets another name that no program looks at.
- A file can be there in part, be gone for a moment while the tool replaces it, or be locked.
- A disk or a network folder can be slow or away. A link that waits for it does not open.
- The clocks of the computers differ.

## Decision

- **One file for everybody**, `viareto.json`, and **a copy of its content on each computer**, `shared.json` in Viareto's own folder. Links open by the copy. A worker thread looks into the folder at the start, after each change on this computer, and every 15 seconds.
- Inspecting a folder gives one settings window a pending choice. The worker must check back with that window before starting to share. Starting an empty folder and accepting existing settings are distinct operations. A file that appears or disappears before the second read requires a fresh choice. The [file store](../../crates/system/src/store.rs) also [publishes a first file only if the name is free](https://docs.rs/tempfile/3.27.0/tempfile/struct.TempPath.html#method.persist_noclobber). This protects writers using the same directory. Separate offline replicas can still diverge.
- Each time a computer starts sharing it picks a fresh random number. A slow read or a failed write from an earlier choice cannot update the new local copy, even if the user picks the same path again. The worker checks the path, the computer number and any saved permission while holding the local lock. It releases the lock for the folder operations.
- **The file is a set of entries** and not one value: each option, each rule, each mode and the order of the rules and of the modes. An entry in the file has the number of changes that each computer has made to it, a version vector. The count says whether one change knew of the other. A clock cannot say that.
- **Both sides are merged** at every look, entry by entry, and what is missing goes back into the file. So it does not matter which file has won: the computer whose file was lost still has its changes and brings them again. The merge gives the same result in any order.
- **Two changes of one entry that did not know of each other** are a conflict. The later one by the clocks counts. Of a rule the other one stays as a rule of its own, switched off and right below, and the user is told. A change counts more than a deletion.
- **What names a browser, a profile or an app belongs to a system**, because its identity is another one there. A rule has a part for each system in one entry, and each part has its own version.
- **What runs a program needs a yes on each computer.** Whoever can write into the folder could otherwise start a program on all computers. The yes is not in the file.

```mermaid
flowchart LR
  subgraph A[Computer A]
    L[Links] --> CA[Copy]
  end
  subgraph F[Folder of the sync tool]
    V[viareto.json]
  end
  subgraph B[Computer B]
    CB[Copy] --- LB[Links]
  end
  CA <-- merge --> V
  V <-- merge --> CB
```

### The sandboxed Mac application

On December 29, 2026, [#362](https://github.com/stokaro/viareto/issues/362) added an optional local permission. The [system port](../../crates/system/src/macos/ffi/bookmarks.rs) keeps an app-scoped bookmark together with the directory's file number and creation time, encoded as a binary property list. The local record stores opaque bytes as Base64. The shared document has no permission field. Older local records remain readable. The ordinary desktop and terminal CLI do not create or require these grants.

A successful folder selection has to produce a grant before the shared file changes. The worker resolves it without presenting UI or mounting a volume, verifies the location and directory identity, and releases it after that exchange, including on failure. A stale but usable bookmark is renewed during synchronization. A read-only look never writes. An invalid grant leaves the local settings in effect. A filesystem that cannot provide a reliable directory identity may require another selection or prevent sharing from the sandbox.

## A deviation from the issue

The issue asks that Viareto writes settings nowhere but in the folder. It also asks that Viareto goes on with the last good state while the file is half written or locked, and that two computers which were offline both keep their changes. The last two need a copy outside of the folder, so there is one. It is no second truth: with the folder in reach it has the same content after each look.

## Other ways

| Way | Why not |
| --- | --- |
| The settings file itself in the folder | One of two files is lost as a whole, and every link reads from a folder that can be slow |
| One file for each computer in the folder | Nothing gets lost in the folder. But nobody can read or edit "the settings" any more, and a Git history has the same change several times |
| Only the time of the last change | A computer whose clock is ahead always wins, and nobody learns that a change was lost |
| A library for such data (Automerge, Yrs) | The file would be binary or full of its bookkeeping. Settings need no merge inside of a text |
| Watching the folder | A folder on a network reports nothing, and the clients of the clouds report differently. Reading one small file every 15 seconds costs next to nothing and works everywhere |

## Limits

- A deletion is remembered for 400 days. A computer that was away longer brings its deleted rules back.
- Somebody who changes the same line on two computers by hand, and merges the two with a tool for texts, decides alone. Viareto takes the result.
- A computer without the running application, on which links start a program for each click, reads and writes the copy. The folder follows with the next start of the application or the next change with `viareto-cli`.

## Checks

Tests in `crates/core/src/sync/tests.rs` have two and three computers in memory: changes at the same time, files that win in either order, half files, a folder that is away, clocks that differ, changes by hand, a newer version, one number for two computers, and random histories of 60 steps after which all computers have to have the same settings and no rule may be lost. `crates/system` has the same with real files.

Not tried: a cloud drive between two real computers with different systems.
