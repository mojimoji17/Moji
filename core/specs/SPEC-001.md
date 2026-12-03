# SPEC-001

## Intent
Structural and feature work that an agent may execute carries a written and frozen
intent statement before execution begins, is judged by a fixed acceptance oracle that
the agent does not author, and can be reverted through a recorded rollback artifact.

## Acceptance oracle
ORACLE-001. The acceptance oracle is fixed before execution and is never authored or
modified by the agent performing the work.

## Rollback
Every change covered by this specification records a rollback artifact naming the
exact revert path.

## Non-goals
This specification does not describe implementation detail. Implementation detail lives
in the check implementations, where it is testable and where its decay is contained.
