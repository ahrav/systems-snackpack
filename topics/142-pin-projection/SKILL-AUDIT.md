# Skill coverage

No change at ahrav/ahrav-claude-plugins revision
`cb2a9161b83b9152b7a0f34ebc83faab806e462a`.

- Rust design review routes pinning to its feasibility and safety reference.
  It covers moving handles, structural projection, replacement, Unpin and destruction.
  Rust code review distinguishes pinned fields from ordinary fields.
- Async API contract design case 23 covers a movable boxed handle to an
  address-sensitive future. Async task lifecycle case 22 covers cancellation
  of a directly owned future. Its polling reference covers storage reuse.
- Cleanup and drop design case 3 and the leak safety reference cover skipped
  destructors. Unsafe review owns manual projections. This example uses
  the standard library's safe option projection.

The executable extraction and cancellation checks belong with the lesson.
The audit found no conflicting recommendation or uncovered design decision.
