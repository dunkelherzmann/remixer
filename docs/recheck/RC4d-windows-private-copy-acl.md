# B204 on Windows

I ran `cargo test --locked -p hrx-core --lib tagged_copy_preserves` on Windows
with generated WAV files. The destination directory granted Everyone inheritable
read access. Both tests read the access rules back with PowerShell.

| Source | Before the fix (9e10ba0) | After (e888d42) |
| --- | --- | --- |
| Owner only, inheritance off | Everyone can read the tagged copy | Only the owner had access |
| Ordinary inherited permissions | Copy ACL differs | The same accounts had the same rights |

The direct tag writer reads the open source handle's access list. It blocks
inheritance from the destination when creating the temporary file and checks
the result before writing audio. The third test rejects a missing, unprotected
or changed access list. Publication renames the same file.

[RC4b](RC4b-desktop-file-safety-linux-windows.md) covers the extension preview.
[RC4c](RC4c-desktop-file-safety-windows-tests.md) records the original failure.
This check used one account. Queued jobs use a separate publication path.
