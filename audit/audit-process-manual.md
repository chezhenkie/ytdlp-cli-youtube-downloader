# Audit process manual

Applies to any existing codebase or subsystem that needs an audit before further work: rewrite, hardening, publication, or a migration. The process is code-first, then documents, then triage, then execution. Work proceeds in passes and batches, not in fixed sessions. Step 4 may span sittings at batch boundaries.

## Scope and passes

Define the scope as a component boundary, meaning the files that ship and run together: a plugin and its patch script, a service and its container, a module and its tests. The boundary includes the built binaries, the installer's generated files and scheduled tasks or units, and the release archive; source and docs alone are not the component.
Record the boundary and what is explicitly out of scope before reading code. Between the start of step 1 and plan acceptance the tree is frozen; only reproduction tooling may be added, and it stays outside the audit folder.

When the scope is too large for one sitting, split it into passes along component boundaries, not along dimensions:

- Pass A: component one, all four lenses.
- Pass B: component two, all four lenses.

A pass divides step 1 only and must fit one session; steps 0, 2, 3, 4 and 5 run once over the whole scope.

Run four lenses inside every pass:

- Security: input trust, filesystem and network reach, credentials, injection, resource exhaustion.
- Compliance: rules the product promised, licenses, privacy, retention, platform constraints, and the public surface: code, marker values and report labels use only generic product names; an external component is named only in its own contract file, never as a code entity. In step 1 this covers only what the code itself promises; the full document comparison is step 2.
- Performance: cost per event, allocations, buffers, timeouts, concurrency limits.
- Quality: correctness of the happy path, error paths, dead code, naming, test strength, documented vs actual behavior.

Reason for component splitting: a dimension split reads every file twice and separates findings that interact. Attachment caps are performance and security at once. Link filtering is compliance and security at once. A buffer is performance and correctness at once. Dimension splits push those to the seam between two documents, where they get lost. Compliance is doc-vs-code by nature, so the full comparison is a lens in step 2, not a pass of its own.

## Steps

Show the list of findings at the end of each step to the user. Triage session is discussed with user after triage run.

**0.** Audit pre-prep. Tasks before the workspace is ready for step 1: matching all documents to code, checking all documents for stale or erroneous claims, cleaning up the workspace, pruning git, and checking that everything is committed or pushed. Open the audit record document under `audit/records/` with the scope header and the empty severity sections; it is the one living audit document for this audit.

**1.** Code-first pass. Read the code and scripts only. No handoff, no design docs, no spec, no changelog. This is deliberate: the point is to find what the code actually does before being told what it is supposed to do. Write the findings into the record document, per component. Every finding names file and line, severity, and the reason it matters. An exposure finding also names who controls the input and the precondition its effect needs. A finding whose effect needs write access to the user's own config, temp, or install folders states that precondition in the finding; triage decides from it, not from the bare exposure.

Artifact check: record the built binary's hash and its format header (PE subsystem on Windows, Mach-O on macOS, ELF on Linux). Every claim about console or GUI, service, startup or version is checked against the built artifact or a run; a source comment is not evidence.

Layer check: every wrapper, script, task, shim, legacy cleanup or generated file names its writer, its consumer and the failure it prevents. A legacy cleanup with no writer or live artifact, or a reason the artifact contradicts, is a finding. A documented external contract is data, not a repo entity.

**2.** Document cross-check. Read the handoff, the docs, the specs, and the changelog. Compare every claim against the code and the artifact. Run every documented install and startup command in a scratch root and compare the generated files, tasks or units and processes. Append contradicting findings to the same audit document. A documented behavior the code does not implement is a finding, not a docs edit.

**3.** Critical triage. Re-read the audit document against itself. Drop duplicates, merge related items, and re-rank by severity and cost. Survival in the code is not acceptance: triage also rejects or records findings whose trigger is not reachable in normal use. Write a second document containing only accepted items. Each item names an id, severity, the findings it closes, who hits the trigger or the precondition it needs, the change, the files touched, the document sentences it changes, the test, live check or build check that proves it and its proof tier (targeted test, batch suite, grep, scratch run, or dispatched workflow run), the risk of doing it, and the decision.
Every finding maps to exactly one item, one rejected line, or one recorded-risk line; the plan ends with a totals table that reconciles to the code document. The audit document stays as the record; the plan document is what gets executed.

Reject with one line when any of these holds:
- The effect needs an attacker who already controls the input's location or channel: write access to the user's own config, temp, or install folders, or a response already authenticated by the transport and digest the product pins. The precondition is the compromise; hardening against it adds code without crossing a boundary, unless the item names a second, independent boundary.
- No trigger is reachable without that precondition: a quoted line with no path from a caller, a dead surface, or an unreachable platform.
- The fix cost (code, tests, and the surface they add) exceeds the effect at Low or Note severity. Record it as an accepted risk instead of an execution item.
An accepted risk recorded for one finding governs the same trust boundary for every other finding: an item that presupposes the opposite trust model reconciles with the recorded decision or is rejected by it. Rejected means the finding does not survive scrutiny; recorded risk means it is real and deliberately not fixed. Do not mix the two lines.

Re-triage after acceptance: when the gate itself changes, edit this manual first, then re-triage the plan under the new gate in its own commit with the totals reconciled, then execute under the new split. An accepted item moves to recorded risk only through that sequence, never by silent omission from a batch.

Tick each finding's disposition in the record document: accepted with its plan item id, recorded risk, or rejected with its one-line reason. Accepted findings stay unticked until Step 4 ticks them with their fix commits.

**4.** Execute the plan, only after the user accepts it and names the phase in a go-ahead. One commit per item or per coherent group, grouped into batches by file cluster. Verify by batch, in the proof tier each item names: a targeted test, scratch run, or grep proof runs for its item, and the full affected suite, verifier, link check, and health check run once at batch end. Land the batch commits first, run the batch verification once, and never push a red batch. Push and run the dispatched workflow proofs once per batch, not once per item, because a workflow item is proved by the run on the pushed sha, never by a local parse. Bisect the batch commits to name a failing item when the batch pass fails. A cancelled job with zero steps never got a runner and is not a failure: rerun the failed job only, once. After a batch, rerun the checks that would fail if it regressed: tests, verifier, link check, health check, using the commands the project documents for the host. A change that touches a running system also needs the live check, at batch end. Stop and report if a batch check fails: do not push on top of a red batch, and do not stack a second fix on an unverified one. A defect the batch verification finds lands as its own fix commit naming the item it came from, never folded silently into the next item. Where the plan pins no wording or constant, the executor picks the smallest consistent choice and records it in the project handoff. The plan document is immutable from acceptance: no done marks and no edits during execution. The record document is the one living audit document: findings from Steps 1 and 2, dispositions from Step 3, fix ticks from Step 4. Execution state lives in the commits, each naming its item, in the record document's ticks, and in the short handoff state. Each batch ticks its findings in the record document with their fix commits, in one tick commit per batch at most. A doc pass per batch closes the sentences the batch falsified.

**5.** Post-audit document check. Repeat step 0 and the artifact and scratch-install checks: match all documents to code and the shipped artifact, check every document for stale or erroneous claims, clean up the workspace, and check that everything is committed or pushed. Then close the audit record: every finding stands ticked with its disposition and fix commit where fixed, ordered by severity in the one record document under `audit/records/`. The record becomes immutable once closed; a later audit gets its own record, and the string of records is the history. Other documents carry current behavior only and point at the record in one line instead of restating audit history or execution state.

## Artifacts

- `audit/records/<scope>-<version>-record.md` - the one living audit document, opened at step 0: findings in steps 1 and 2, dispositions ticked in step 3, fix commits ticked per batch in step 4, immutable once closed at step 5. One per audit; the string of records under `audit/records/` is the history.
- `audit-<scope>-plan.md` - step 3, triaged and accepted items only, with the rejected lines and the closure table; immutable from acceptance
- commits - step 4, each naming the item it closes

Keep both documents in the repository's audit folder, not on a desktop or in chat.

## Evidence rules

- Every finding names file and line. No finding without a reproduction or a quoted line.
- A quoted line proves only the source text; runtime behavior, install output and startup need a command output from the artifact or a scratch install.
- No fix is designed in step 1. Step 1 observes.
- A finding rejected in triage gets one line saying why, so it is not re-raised next session.
- No change lands in step 4 without a test, live check or build check that fails when the change is reverted. The executor runs that check, and a revert or mutation run only where the plan check names one. A check that echoes the code under test does not carry the revert property, whatever its result.
- Numbers come from a command, not from memory: test counts, sizes, timings, versions.
- Quote the minimum; a live secret is named by location and length, never by its characters.
- Severity is fixed by effect, not feeling:
  - Critical: data loss, credential exposure, remote execution, or a silent wrong result on the main path.
  - High: a false documented guarantee, or a failure that needs manual repair. A false comment or design note that states a runtime property is a false documented guarantee.
  - Medium: bounded wrong behavior, or an exposure with a precondition reachable in normal use. An exposure whose precondition is control of the input itself is not Medium.
  - Low: hygiene with no visible effect today. Low and Note do not become execution items by default: triage names the visible effect or the cost break-even, or records the item as an accepted risk.
  - Note: a decision, risk or observation, not a defect.

## Session boundary

If the audit cannot finish in one sitting, stop at a commit boundary and record the state in the handoff. Step 4 commonly spans sittings: stop at a batch boundary or after any landed item, never mid-item. A batch whose verification pass has not run is recorded as unverified in the handoff. The handoff then carries: the scope, which steps are closed, the path of both documents, the next step, and for Step 4 the record document path with its tick count, the last commit, the batch verification state, the origin state, pending workflow runs, and the doc-pass state. The handoff carries state and pointers, not a copy of the spec: a rule the specsheet states lives there once, and the handoff names the section. A handoff that duplicates the specsheet goes stale silently and stops being read. A half-written audit document is worse than none.
