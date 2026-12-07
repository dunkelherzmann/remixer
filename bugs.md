# Bugs

Bugs Herbert reports, in order. Ticked once fixed.

- [x] 2026-12-07 (Mac): **A burst could break a host's request limit.** *Found in testing*: R05's `a_burst_keeps_the_host_limit` failed once in check.sh under load, with two requests 84.3 ms apart against a 100 ms limit. The queue booked each request's slot ahead, so a thread that woke late from its wait went closer to the next one than the limit allows; each request now goes at least the interval after the one before it really went, and the test server stamps requests as it accepts them. #15
- [x] **check.sh breaks on a branch name with a single quote** (*found* 2026-12-07 by the Reviewer on #14). The branch name goes to the Linux worker inside single quotes, so a `'` in it (git allows one) breaks the command there. The check then fails loudly; it can't pass falsely. Branches here are `claude/…` and `feat/…`. Fix: refuse names with characters outside `A-Za-z0-9/._-` before building the command, with a case in `scripts/tests/test_check.py`. **Fixed:** check.sh refuses such a name (exit 2) before taking any slot; `test_a_branch_name_the_worker_command_cannot_quote_is_refused`.
