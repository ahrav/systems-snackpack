# Skill coverage

No change at ahrav/ahrav-claude-plugins revision
`cb2a9161b83b9152b7a0f34ebc83faab806e462a`. Paths are relative to that
revision. Case numbers are `id` values in each skill's `evals/evals.json`.

- `design-review/skills/rust-design-review` routes `Pin` to its
  `references/rust-feasibility-and-safety.md`. That reference covers moving
  handles, structural projection, replacement, Unpin and destruction.
  `code-review/skills/rust-code-reviewer/references/correctness-safety.md`
  distinguishes pinned fields from ordinary fields.
- `design-review/skills/async-api-contract-design` case 23 covers a movable
  boxed handle to an address-sensitive future.
  `design-review/skills/async-task-lifecycle-and-cancellation-design` case 22
  covers cancellation of a directly owned future. Its
  `references/future-polling-retained-state-and-completion.md` covers storage
  reuse.
- `design-review/skills/cleanup-and-drop-design` case 3 and its
  `references/leak-safety-contract.md` cover skipped destructors.
  `low-level-systems/skills/unsafe-review` owns manual projections. This
  example uses the standard library's safe option projection.

The executable extraction and cancellation checks belong with the lesson.
The audit found no conflicting recommendation or uncovered design decision.
