# Bugs

Bugs Herbert reports, in order. Ticked once fixed.

- [x] 2026-12-07 (Mac): **A burst could break a host's request limit.** *Found in testing*: R05's `a_burst_keeps_the_host_limit` failed once in check.sh under load, with two requests 84.3 ms apart against a 100 ms limit. The queue booked each request's slot ahead, so a thread that woke late from its wait went closer to the next one than the limit allows; each request now goes at least the interval after the one before it really went, and the test server stamps requests as it accepts them. #PR
